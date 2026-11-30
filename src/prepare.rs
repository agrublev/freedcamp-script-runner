//! Turn a task into the exact command fsr starts: program, arguments,
//! environment and working folder. `--dry-run` prints this; the runner spawns it.

use crate::interp::{self, Kind};
use crate::parse::Task;
use crate::project::Unit;
use crate::runner::{RunOpts, command_line};
use crate::task::parse_task;
use crate::vars;
use anyhow::{Result, bail};
use std::path::{Path, PathBuf};

#[derive(Debug)]
pub struct Prepared {
    pub program: PathBuf,
    pub args: Vec<String>,
    /// Variables fsr sets on top of the inherited environment, in order.
    pub env: Vec<(String, String)>,
    /// Inherited variables the task must not see.
    pub remove: Vec<&'static str>,
    pub cwd: PathBuf,
    /// A script file to delete when the task ends.
    pub tmp: Option<PathBuf>,
    /// How the script runs, e.g. `bash -e -c`.
    pub how: String,
    /// The script after `{{NAME}}` templating.
    pub script: String,
    /// Extra line shown when the task fails.
    pub fail_note: Option<String>,
    /// Names that came from `.env` files (their values stay out of `--dry-run`).
    pub dotenv_keys: Vec<String>,
    /// What is left of the command-line arguments (`$@`).
    pub rest: Vec<String>,
}

fn set(env: &mut Vec<(String, String)>, k: &str, v: &str) {
    match env.iter_mut().find(|(ek, _)| ek == k) {
        Some(e) => e.1 = v.into(),
        None => env.push((k.into(), v.into())),
    }
}

fn ambient(k: &str) -> bool {
    std::env::var_os(k).is_some()
}

/// PATH for tasks: the project's `node_modules/.bin`, fsr's own folder, then
/// the inherited PATH.
pub fn child_path(root: &Path, self_exe: &Path) -> std::ffi::OsString {
    let mut parts = vec![root.join("node_modules").join(".bin")];
    if let Some(d) = self_exe.parent() {
        parts.push(d.to_path_buf());
    }
    if let Some(p) = std::env::var_os("PATH") {
        parts.extend(std::env::split_paths(&p));
    }
    std::env::join_paths(parts).unwrap_or_default()
}

fn find_program(
    programs: &[interp::Program],
    path: &std::ffi::OsStr,
    cwd: &Path,
) -> Option<(PathBuf, usize)> {
    programs
        .iter()
        .enumerate()
        .find_map(|(i, (p, _))| Some((which::which_in(p, Some(path), cwd).ok()?, i)))
}

/// Only a task that itself calls fsr's encryption sees `FSR_SECRET`.
fn wants_secret(script: &str) -> bool {
    ["FSR_SECRET", "fsr encrypt", "fsr decrypt"]
        .iter()
        .any(|n| script.contains(n))
}

fn rand_hex() -> String {
    use std::hash::{BuildHasher, Hasher};
    let mut h = std::collections::hash_map::RandomState::new().build_hasher();
    h.write_u32(std::process::id());
    format!("{:08x}", h.finish() as u32)
}

/// Prefix of the script files fsr writes for JavaScript and TypeScript tasks.
pub const TASK_FILE: &str = ".fsr-task-";

/// Remove script files left behind by an fsr that was killed before it could
/// clean up. A file is stale when the process that wrote it is gone.
pub fn sweep_stale(dir: &Path) {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    for e in rd.filter_map(|e| e.ok()) {
        let name = e.file_name().to_string_lossy().to_string();
        let Some(rest) = name.strip_prefix(TASK_FILE) else {
            continue;
        };
        if ![".mjs", ".cjs", ".mts"].iter().any(|x| name.ends_with(x)) {
            continue;
        }
        let stale = match rest
            .split_once('-')
            .and_then(|(pid, _)| pid.parse::<u32>().ok())
        {
            Some(pid) => !process_alive(pid),
            // Files from fsr 7.7 and earlier carry no process id.
            None => e
                .metadata()
                .and_then(|m| m.modified())
                .ok()
                .and_then(|t| t.elapsed().ok())
                .is_some_and(|age| age > std::time::Duration::from_secs(3600)),
        };
        if stale {
            let _ = std::fs::remove_file(e.path());
        }
    }
}

#[cfg(unix)]
fn process_alive(pid: u32) -> bool {
    use nix::errno::Errno;
    use nix::sys::signal::kill;
    use nix::unistd::Pid;
    pid == std::process::id() || !matches!(kill(Pid::from_raw(pid as i32), None), Err(Errno::ESRCH))
}

#[cfg(not(unix))]
fn process_alive(pid: u32) -> bool {
    // No cheap check here: treat other processes as alive and leave the file.
    let _ = pid;
    true
}

fn quote_cmd(s: &str) -> String {
    if s.chars()
        .all(|c| c.is_ascii_alphanumeric() || "/._-+:=\\".contains(c))
    {
        s.to_string()
    } else {
        format!("\"{}\"", s.replace('"', "\"\""))
    }
}

/// Environment for a task, lowest priority first: the fscripts.md ` ```env `
/// block and `.env` files (both only for names not already set), the
/// NODE_ENV/FSR_ENV defaults, the profile, the task's `env:` lines, its
/// inline `KEY=value` prefix, and its named arguments.
fn environment(
    unit: &Unit,
    opts: &RunOpts,
    inline: &[(String, String)],
    named: &[(String, String)],
) -> Vec<(String, String)> {
    let mut env: Vec<(String, String)> = Vec::new();
    let defaults = unit.project.parsed.vars.iter().chain(&unit.project.dotenv);
    for (k, v) in defaults {
        if !ambient(k) {
            set(&mut env, k, v);
        }
    }
    // An inherited NODE_ENV wins over the "development" default.
    for k in ["NODE_ENV", "FSR_ENV"] {
        if !ambient(k) && !env.iter().any(|(ek, _)| ek == k) {
            set(&mut env, k, "development");
        }
    }
    let profile = opts.profile.as_ref().or(unit.task.env.as_ref());
    if let Some(p) = profile {
        set(&mut env, "NODE_ENV", p);
        set(&mut env, "FSR_ENV", p);
    }
    for (k, v) in unit.task.vars.iter().chain(inline).chain(named) {
        set(&mut env, k, v);
    }
    set(&mut env, "FSR_TASK", &unit.task.name);
    set(&mut env, "FSR_ROOT", &unit.project.root.to_string_lossy());
    set(
        &mut env,
        "FSR_INVOCATION_DIR",
        &opts.invocation_dir.to_string_lossy(),
    );
    if !ambient("NO_COLOR") {
        set(&mut env, "FORCE_COLOR", "1");
    }
    env
}

/// Build the command for `unit`. With `write` false (`--dry-run`) no script
/// file is created.
pub fn prepare(unit: &Unit, opts: &RunOpts, write: bool) -> Result<Prepared> {
    let task = &unit.task;
    if task.script.trim().is_empty() {
        bail!(
            "task '{}' has no script: put a fenced code block (```bash) right under its heading or its one-paragraph description",
            task.name
        );
    }
    let bound = vars::bind_args(task, &unit.args)?;
    let mut known: Vec<(String, String)> = unit.project.parsed.vars.clone();
    known.extend(unit.project.dotenv.iter().cloned());
    known.extend(task.vars.iter().cloned());
    known.extend(bound.named.iter().cloned());
    let templated = Task {
        script: vars::template(&task.script, &known),
        // The profile's NODE_ENV is added in `environment`.
        env: None,
        ..task.clone()
    };
    let script = parse_task(&templated);
    let root = &unit.project.root;
    let cwd = match &task.dir {
        Some(d) => root.join(vars::template(d, &known)),
        None => root.clone(),
    };
    if !cwd.is_dir() {
        bail!(
            "task '{}' runs in '{}', which is not a folder (dir: {})",
            task.name,
            cwd.display(),
            task.dir.as_deref().unwrap_or(".")
        );
    }
    let env = {
        let mut e = environment(unit, opts, &script.env, &bound.named);
        let path = child_path(root, &opts.self_exe);
        set(&mut e, "PATH", &path.to_string_lossy());
        e
    };
    let path = std::ffi::OsString::from(&env.iter().find(|(k, _)| k == "PATH").unwrap().1);
    let mut p = Prepared {
        program: PathBuf::new(),
        args: Vec::new(),
        env,
        remove: if wants_secret(&templated.script) {
            Vec::new()
        } else {
            vec!["FSR_SECRET"]
        },
        cwd: cwd.clone(),
        tmp: None,
        how: String::new(),
        script: templated.script.clone(),
        fail_note: None,
        dotenv_keys: unit
            .project
            .dotenv
            .iter()
            .map(|(k, _)| k.clone())
            .filter(|k| !ambient(k))
            .collect(),
        rest: bound.rest.clone(),
    };
    let missing = |what: &str, programs: &[interp::Program]| {
        let names: Vec<&str> = programs.iter().map(|(n, _)| *n).collect();
        anyhow::anyhow!(
            "task '{}' is a {what} block and needs {} on your PATH",
            task.name,
            names.join(" or ")
        )
    };

    let lookup = interp::lookup(task.lang.as_deref());
    let in_project = matches!(lookup, Some(i) if matches!(i.kind, Kind::ProjectFile(_)));
    // A `#!` first line picks the program, whatever the fence says. JavaScript
    // and TypeScript keep their own route: they must run beside the project.
    if !in_project && let Some((program, pre)) = interp::shebang(&templated.script) {
        let file =
            std::env::temp_dir().join(format!("fsr-task-{}-{}", std::process::id(), rand_hex()));
        if write {
            std::fs::write(&file, &templated.script)?;
            p.tmp = Some(file.clone());
        }
        let Ok(found) = which::which_in(&program, Some(&path), &cwd) else {
            bail!(
                "task '{}' starts with a #! line for '{program}', which is not on your PATH",
                task.name
            );
        };
        p.program = found;
        p.args = pre;
        p.args.push(file.to_string_lossy().to_string());
        p.args.extend(bound.rest);
        p.how = format!("{program} (from the #! line)");
        return Ok(p);
    }

    let Some(it) = lookup else {
        bail!(
            "task '{}' is a `{}` block, which fsr can't run.\n  Supported: {}.\n  For anything else, start the block with a #! line, e.g. `#!/usr/bin/env {}`.",
            task.name,
            task.lang.as_deref().unwrap_or(""),
            interp::SUPPORTED,
            task.lang.as_deref().unwrap_or("program")
        );
    };
    match it.kind {
        Kind::Shell => {
            let line = command_line(&script, &opts.self_exe);
            let has = |f: &str| task.flags.iter().any(|x| x == f);
            let mut flags: Vec<&str> = Vec::new();
            if !has("noerrexit") {
                flags.push("-e");
            }
            let pipefail = has("pipefail")
                || std::env::var_os("FSR_PIPEFAIL").is_some_and(|v| !v.is_empty() && v != "0");
            if pipefail && it.name != "sh" {
                flags.extend(["-o", "pipefail"]);
            }
            let found = find_program(it.programs, &path, &cwd).or_else(|| {
                // A `bash` block on a machine without bash still runs in sh.
                (it.name != "sh")
                    .then(|| find_program(&[("sh", &[])], &path, &cwd))
                    .flatten()
            });
            match found {
                Some((program, _)) => {
                    let shell = program
                        .file_stem()
                        .map(|s| s.to_string_lossy().to_string())
                        .unwrap_or_default();
                    if shell != it.name {
                        flags.retain(|f| *f == "-e");
                        eprintln!(
                            "\x1b[33mwarning:\x1b[0m {} is not installed; running '{}' with {shell}",
                            it.name, task.name
                        );
                    }
                    p.how = format!("{shell} {} -c", flags.join(" ")).replace("  ", " ");
                    p.program = program;
                    p.args = flags.iter().map(|f| f.to_string()).collect();
                    p.args.push("-c".into());
                    p.args.push(line);
                    p.args.push(task.name.clone());
                    p.args.extend(bound.rest);
                }
                None if cfg!(windows) => {
                    // No sh or bash (no Git for Windows): cmd runs one-liners.
                    let mut line = line;
                    for a in &bound.rest {
                        line.push(' ');
                        line.push_str(&quote_cmd(a));
                    }
                    p.how = "cmd /C (install Git for Windows to run it in bash)".into();
                    p.program = PathBuf::from("cmd");
                    p.args = vec!["/C".into(), line];
                }
                None => return Err(missing(it.name, it.programs)),
            }
        }
        Kind::Inline { flag, dashes } => {
            let (program, i) = find_program(it.programs, &path, &cwd)
                .ok_or_else(|| missing(it.name, it.programs))?;
            let code = match it.name {
                "php" => templated
                    .script
                    .trim_start()
                    .trim_start_matches("<?php")
                    .to_string(),
                _ => templated.script.clone(),
            };
            p.how = format!("{} {flag}", it.programs[i].0);
            p.program = program;
            p.args = vec![flag.into(), code];
            if dashes && !bound.rest.is_empty() {
                p.args.push("--".into());
            }
            p.args.extend(bound.rest);
        }
        Kind::ProjectFile(ext) | Kind::TempFile(ext) => {
            let (program, i) = find_program(it.programs, &path, &cwd)
                .ok_or_else(|| missing(it.name, it.programs))?;
            let in_project = matches!(it.kind, Kind::ProjectFile(_));
            let file = if in_project {
                cwd.join(format!(
                    "{TASK_FILE}{}-{}.{ext}",
                    std::process::id(),
                    rand_hex()
                ))
            } else {
                std::env::temp_dir().join(format!(
                    "fsr-task-{}-{}.{ext}",
                    std::process::id(),
                    rand_hex()
                ))
            };
            if write {
                if in_project {
                    sweep_stale(&cwd);
                }
                // Blank lines first, so line numbers in an error are the
                // line numbers of fscripts.md.
                let pad = if in_project && !templated.script.starts_with("#!") {
                    task.line.saturating_sub(1)
                } else {
                    0
                };
                let body = format!("{}{}", "\n".repeat(pad), templated.script);
                std::fs::write(&file, body)
                    .map_err(|e| anyhow::anyhow!("writing {}: {e}", file.display()))?;
                p.tmp = Some(file.clone());
                if pad > 0 {
                    p.fail_note = Some(format!(
                        "'{}' is the {} block at line {} of {}; line numbers in the error above are lines of that file.",
                        task.name,
                        it.name,
                        task.line,
                        unit.project.file().display()
                    ));
                }
            }
            let (name, pre) = it.programs[i];
            p.how = format!("{name} {}", pre.join(" ")).trim().to_string();
            p.program = program;
            p.args = pre.iter().map(|a| a.to_string()).collect();
            p.args.push(file.to_string_lossy().to_string());
            p.args.extend(bound.rest);
        }
    }
    Ok(p)
}

/// The `--dry-run` report for one task.
pub fn describe(unit: &Unit, p: &Prepared) -> String {
    let mut out = String::new();
    let at = if unit.task.line > 0 {
        format!("{}:{}", unit.project.file().display(), unit.task.line)
    } else {
        unit.project.file().display().to_string()
    };
    out.push_str(&format!("{}  ({at})\n", unit.task.name));
    out.push_str(&format!("  runs with: {}\n", p.how));
    out.push_str(&format!("  folder:    {}\n", p.cwd.display()));
    let shown: Vec<String> = p
        .env
        .iter()
        .filter(|(k, _)| k != "PATH")
        .map(|(k, v)| {
            if p.dotenv_keys.contains(k) {
                format!("{k}=<from .env>")
            } else {
                format!("{k}={v}")
            }
        })
        .collect();
    out.push_str(&format!("  env:       {}\n", shown.join(" ")));
    if !p.rest.is_empty() {
        out.push_str(&format!("  arguments: {}\n", p.rest.join(" ")));
    }
    out.push_str("  script:\n");
    for l in p.script.lines() {
        out.push_str(&format!("    {l}\n"));
    }
    out
}
