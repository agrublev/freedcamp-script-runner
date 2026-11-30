//! Port of `lib/running/{runCLICommand,runSequence,runParallel}.js`, with the
//! reliability fixes the JS lacks:
//! * the child's exit code is propagated (JS only logged it and exited 0),
//! * `run-s` stops at the first failing task (fail-fast),
//! * `run-p` terminates the remaining siblings when one fails,
//! * SIGINT/SIGTERM/SIGHUP are forwarded to children and reflected in the
//!   exit code (128 + signal) instead of orphaning them.
//!
//! On top of that: tasks take arguments, run their `requires:` first, can be
//! skipped when their `sources:` did not change, and `--dry-run` prints the
//! command instead of running it (see `crate::prepare`).
//!
//! Lifecycle hooks (`pre-task`, `post-task`, `task-error`) are fired through
//! [`Hooks`] sinks: the JS plugin host (`crate::plugins`) and native built-ins.

use crate::prepare::{self, Prepared};
use crate::project::{Unit, Workspace};
use crate::task::Script;
use anyhow::{Result, bail};
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

/// Receives lifecycle hooks (same names/data as `lib/plugins/hooks.js`).
pub trait Hooks: Send + Sync {
    fn fire(&self, name: &str, data: serde_json::Value);
}

pub type HookList = Vec<Arc<dyn Hooks>>;

pub fn fire(hooks: &HookList, name: &str, data: serde_json::Value) {
    for h in hooks {
        h.fire(name, data.clone());
    }
}

#[derive(Clone)]
pub struct RunOpts {
    /// Folder fsr was started in (tasks run in the folder of their fscripts.md).
    pub invocation_dir: PathBuf,
    /// Path of the running fsr binary (used for `fsr …` / `yarn fsr …` tasks).
    pub self_exe: PathBuf,
    /// Active profile; with one, children get NODE_ENV/FSR_ENV = profile.
    pub profile: Option<String>,
    pub quiet: bool,
    pub hooks: HookList,
    /// Print each command instead of running it.
    pub dry_run: bool,
    /// Run even when `sources:` say the task is up to date.
    pub force: bool,
    /// Colours and the task header line: on for a terminal, off when piped.
    pub fancy: bool,
}

const POLL: Duration = Duration::from_millis(20);
pub(crate) const GRACE: Duration = Duration::from_secs(5);

/// Build the shell command line for a non-JS task (same rules as runCLICommand.js).
pub fn command_line(script: &Script, self_exe: &Path) -> String {
    let me = shell_quote(&self_exe.to_string_lossy());
    let join = |a: &str, b: &str| {
        [a, b]
            .iter()
            .filter(|s| !s.is_empty())
            .cloned()
            .collect::<Vec<_>>()
            .join(" ")
    };
    let full = script.full.as_str();
    if script.kind == "fsr" {
        return join(&me, full).trim().to_string();
    }
    let is_pm = matches!(
        script.kind.as_str(),
        "yarn" | "npm" | "pnpm" | "npx" | "bun"
    );
    if is_pm
        && (full == "fsr"
            || full.starts_with("fsr ")
            || full.starts_with("fsr\t")
            || full.starts_with("fsr\n"))
    {
        let rest = full.trim_start_matches("fsr").trim_start();
        return join(&me, rest).trim().to_string();
    }
    join(&script.kind, full).trim().to_string()
}

fn shell_quote(s: &str) -> String {
    if s.chars()
        .all(|c| c.is_ascii_alphanumeric() || "/._-+:".contains(c))
    {
        s.to_string()
    } else {
        format!("'{}'", s.replace('\'', "'\\''"))
    }
}

/// A spawned task, plus a temp file to clean up for script-file tasks.
pub struct Running {
    pub name: String,
    pub child: Child,
    tmp: Option<PathBuf>,
    started: Instant,
    fail_note: Option<String>,
    readers: Vec<std::thread::JoinHandle<()>>,
}

impl Running {
    /// Wait for the output threads of a prefixed (`run-p`) task.
    fn finish_output(&mut self) {
        for r in self.readers.drain(..) {
            let _ = r.join();
        }
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        if let Some(t) = self.tmp.take() {
            let _ = std::fs::remove_file(t);
        }
    }
}

/// How a task is attached to the terminal.
#[derive(Clone, Copy, PartialEq)]
pub enum Mode {
    /// Shares fsr's terminal and process group: Ctrl-C and prompts work.
    Foreground,
    /// Own process group, so the whole tree can be stopped (`--watch`).
    Group,
    /// Own process group, and every output line starts with the task name
    /// (`run-p`). The number picks the colour.
    Prefixed(usize),
}

fn command(p: &Prepared) -> Command {
    let mut cmd = Command::new(&p.program);
    cmd.args(&p.args).current_dir(&p.cwd);
    for (k, v) in &p.env {
        cmd.env(k, v);
    }
    for k in &p.remove {
        cmd.env_remove(k);
    }
    cmd
}

fn prefix_lines<R: Read + Send + 'static>(
    stream: R,
    label: String,
    to_stderr: bool,
) -> std::thread::JoinHandle<()> {
    std::thread::spawn(move || {
        let mut reader = BufReader::new(stream);
        let mut line = Vec::new();
        while let Ok(n) = reader.read_until(b'\n', &mut line) {
            if n == 0 {
                break;
            }
            let text = String::from_utf8_lossy(&line);
            let text = text.trim_end_matches(['\n', '\r']);
            if to_stderr {
                eprintln!("{label} {text}");
            } else {
                println!("{label} {text}");
            }
            line.clear();
        }
    })
}

const PREFIX_COLORS: &[u8] = &[36, 35, 33, 32, 34, 31];

/// Spawn a task.
pub fn spawn(unit: &Unit, opts: &RunOpts, mode: Mode) -> Result<Running> {
    let name = unit.task.name.clone();
    let p = prepare::prepare(unit, opts, true)?;
    fire(
        &opts.hooks,
        "pre-task",
        serde_json::json!({"taskName": name}),
    );
    let started = Instant::now();
    let mut cmd = command(&p);
    #[cfg(unix)]
    if mode != Mode::Foreground {
        use std::os::unix::process::CommandExt;
        cmd.process_group(0);
    }
    if let Mode::Prefixed(_) = mode {
        cmd.stdout(Stdio::piped()).stderr(Stdio::piped());
    }
    if !opts.quiet && opts.fancy && !matches!(mode, Mode::Prefixed(_)) {
        // fsrLog.log(chalk.green.bgHex("#181c24").bold("[HH:mm:ss]") + chalk.bgHex("#181c24").bold.hex("#8c91a7")(" name: "))
        let t = chrono::Local::now().format("%H:%M:%S");
        println!(
            "\x1b[90m{t}\x1b[39m \x1b[90;1m[LOG]\x1b[0m \x1b[48;2;24;28;36;32;1m[{t}]\x1b[0m\x1b[48;2;24;28;36;1;38;2;140;145;167m {name}: \x1b[0m"
        );
    }
    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            if let Some(t) = &p.tmp {
                let _ = std::fs::remove_file(t);
            }
            let msg = format!("spawning task '{name}' ({}): {e}", p.program.display());
            fire(
                &opts.hooks,
                "task-error",
                serde_json::json!({"taskName": name, "duration": 0, "error": msg}),
            );
            bail!(msg);
        }
    };
    let mut readers = Vec::new();
    if let Mode::Prefixed(i) = mode {
        let label = if opts.fancy {
            format!(
                "\x1b[{}m[{name}]\x1b[0m",
                PREFIX_COLORS[i % PREFIX_COLORS.len()]
            )
        } else {
            format!("[{name}]")
        };
        if let Some(out) = child.stdout.take() {
            readers.push(prefix_lines(out, label.clone(), false));
        }
        if let Some(err) = child.stderr.take() {
            readers.push(prefix_lines(err, label, true));
        }
    }
    Ok(Running {
        name,
        child,
        tmp: p.tmp,
        started,
        fail_note: p.fail_note,
        readers,
    })
}

/// Map an exit status to a shell-style code (128 + signal when killed).
pub fn exit_code(st: ExitStatus) -> i32 {
    if let Some(c) = st.code() {
        return c;
    }
    #[cfg(unix)]
    {
        use std::os::unix::process::ExitStatusExt;
        if let Some(s) = st.signal() {
            return 128 + s;
        }
    }
    1
}

/// Signals received by fsr itself (0 = none). Registering replaces the default
/// "die immediately" action so fsr can forward and wait for children.
pub fn install_signal_flag() -> Arc<AtomicUsize> {
    let flag = Arc::new(AtomicUsize::new(0));
    #[cfg(unix)]
    for sig in [
        signal_hook::consts::SIGINT,
        signal_hook::consts::SIGTERM,
        signal_hook::consts::SIGHUP,
    ] {
        let _ = signal_hook::flag::register_usize(sig, Arc::clone(&flag), sig as usize);
    }
    flag
}

#[cfg(unix)]
pub(crate) fn send(pid: u32, sig: i32, group: bool) {
    use nix::sys::signal::{Signal, kill, killpg};
    use nix::unistd::Pid;
    if let Ok(s) = Signal::try_from(sig) {
        let p = Pid::from_raw(pid as i32);
        let _ = if group { killpg(p, s) } else { kill(p, s) };
    }
}

/// One line for a task that failed or was stopped, and its `task-error` hook.
/// `reported` tells the built-in notifier the line is already on screen.
pub(crate) fn report_end(r: &Running, code: i32, interrupted: bool, opts: &RunOpts) {
    let duration = r.started.elapsed().as_millis() as u64;
    if code == 0 {
        fire(
            &opts.hooks,
            "post-task",
            serde_json::json!({"taskName": r.name, "duration": duration, "success": true}),
        );
        return;
    }
    let error = if interrupted {
        "interrupted".to_string()
    } else {
        format!("exit code {code}")
    };
    fire(
        &opts.hooks,
        "task-error",
        serde_json::json!({"taskName": r.name, "duration": duration, "error": error, "reported": true, "interrupted": interrupted}),
    );
    if interrupted {
        if opts.fancy {
            eprintln!("\x1b[90mTask interrupted: {}\x1b[0m", r.name);
        } else {
            eprintln!("Task interrupted: {}", r.name);
        }
        return;
    }
    if opts.fancy {
        eprintln!(
            "\x1b[90m{}\x1b[39m \x1b[31;1m× [ERROR]\x1b[0m \x1b[31mTask '{}' failed with exit code {code}\x1b[39m",
            chrono::Local::now().format("%H:%M:%S"),
            r.name
        );
    } else {
        eprintln!("error: task '{}' failed with exit code {code}", r.name);
    }
    if let Some(note) = &r.fail_note {
        eprintln!("  {note}");
    }
}

/// Wait for a set of children. `group`: on first failure, terminate the rest
/// (run-p). Returns the first non-zero code (or 0).
pub fn wait_all(
    mut running: Vec<Running>,
    group: bool,
    signals: &AtomicUsize,
    opts: &RunOpts,
) -> i32 {
    let mut first_fail: Option<i32> = None;
    let mut forwarded = 0usize;
    let mut kill_deadline: Option<Instant> = None;
    while !running.is_empty() {
        let sig = signals.load(Ordering::SeqCst);
        if sig != 0 && sig != forwarded {
            forwarded = sig;
            // Terminal Ctrl-C already reaches same-group children; forward to
            // own-group children, and forward TERM/HUP to everyone.
            #[cfg(unix)]
            for r in &running {
                if group || sig != signal_hook::consts::SIGINT as usize {
                    send(r.child.id(), sig as i32, group);
                }
            }
            first_fail.get_or_insert(128 + sig as i32);
            kill_deadline.get_or_insert(Instant::now() + GRACE);
        }
        let mut i = 0;
        while i < running.len() {
            match running[i].child.try_wait() {
                Ok(Some(st)) => {
                    let code = exit_code(st);
                    let mut r = running.remove(i);
                    r.finish_output();
                    // A task stopped by fsr (a signal, or a failed sibling)
                    // was interrupted; it did not fail by itself.
                    let stopped = forwarded != 0 || (group && first_fail.is_some());
                    report_end(&r, code, code != 0 && stopped, opts);
                    if code != 0 && first_fail.is_none() {
                        first_fail = Some(code);
                        if group && !running.is_empty() {
                            #[cfg(unix)]
                            for o in &running {
                                eprintln!("[fsr] stopping '{}'", o.name);
                                send(o.child.id(), nix::libc::SIGTERM, true);
                            }
                            kill_deadline = Some(Instant::now() + GRACE);
                        }
                    }
                }
                Ok(None) => i += 1,
                Err(e) => {
                    eprintln!("[fsr] wait failed for '{}': {e}", running[i].name);
                    running.remove(i);
                    first_fail.get_or_insert(1);
                }
            }
        }
        if kill_deadline.is_some_and(|d| Instant::now() > d) {
            for r in &mut running {
                #[cfg(unix)]
                send(r.child.id(), nix::libc::SIGKILL, group);
                #[cfg(not(unix))]
                let _ = r.child.kill();
            }
            kill_deadline = None;
        }
        if !running.is_empty() {
            std::thread::sleep(POLL);
        }
    }
    first_fail.unwrap_or(0)
}

/// `roots` plus everything they require, each once, dependencies first.
/// Returns (tasks that must finish first, the requested tasks still to run).
pub fn plan(ws: &Workspace, roots: Vec<Unit>) -> Result<(Vec<Unit>, Vec<Unit>)> {
    fn visit(
        ws: &Workspace,
        unit: &Unit,
        stack: &mut Vec<String>,
        out: &mut Vec<Unit>,
    ) -> Result<()> {
        for dep in &unit.task.requires {
            let d = ws
                .resolve(dep, &unit.project)
                .map_err(|e| anyhow::anyhow!("task '{}' requires '{dep}': {e}", unit.task.name))?;
            if stack.contains(&d.task.name) || d.key() == unit.key() {
                bail!(
                    "tasks require each other in a loop: {} → {}",
                    stack.join(" → "),
                    d.task.name
                );
            }
            if out.iter().any(|o| o.key() == d.key()) {
                continue;
            }
            stack.push(d.task.name.clone());
            visit(ws, &d, stack, out)?;
            stack.pop();
            out.push(d);
        }
        Ok(())
    }
    let mut deps = Vec::new();
    for r in &roots {
        visit(ws, r, &mut vec![r.task.name.clone()], &mut deps)?;
    }
    let roots = roots
        .into_iter()
        .filter(|r| !deps.iter().any(|d| d.key() == r.key()))
        .collect();
    Ok((deps, roots))
}

/// Resolve `name` and attach its command-line arguments.
pub fn unit(ws: &Workspace, name: &str, args: &[String]) -> Result<Unit> {
    let mut u = ws.resolve(name, &ws.main)?;
    u.args = args.to_vec();
    Ok(u)
}

fn note(opts: &RunOpts, msg: &str) {
    if opts.fancy {
        println!("\x1b[90m{msg}\x1b[0m");
    } else {
        println!("{msg}");
    }
}

/// Run one task to the end. `Ok(None)` = skipped (dry run or up to date).
fn run_unit(u: &Unit, opts: &RunOpts, sig: &AtomicUsize) -> Result<Option<i32>> {
    if opts.dry_run {
        print!(
            "{}",
            prepare::describe(u, &prepare::prepare(u, opts, false)?)
        );
        return Ok(None);
    }
    if !opts.force && crate::uptodate::is_fresh(u) {
        note(
            opts,
            &format!(
                "✓ {} is up to date (its sources did not change); --force runs it anyway",
                u.task.name
            ),
        );
        return Ok(None);
    }
    let r = spawn(u, opts, Mode::Foreground)?;
    let code = wait_all(vec![r], false, sig, opts);
    if code == 0 {
        crate::uptodate::record(u);
    }
    Ok(Some(code))
}

/// Sequential, fail-fast.
fn run_units(units: &[Unit], opts: &RunOpts, sig: &AtomicUsize) -> Result<i32> {
    for u in units {
        if let Some(code) = run_unit(u, opts, sig)?
            && code != 0
        {
            return Ok(code);
        }
        let s = sig.load(Ordering::SeqCst);
        if s != 0 {
            return Ok(128 + s as i32);
        }
    }
    Ok(0)
}

pub fn run_one(
    ws: &Workspace,
    name: &str,
    args: &[String],
    opts: &RunOpts,
    sig: &AtomicUsize,
) -> Result<i32> {
    let (mut units, roots) = plan(ws, vec![unit(ws, name, args)?])?;
    units.extend(roots);
    run_units(&units, opts, sig)
}

/// Sequential, fail-fast.
pub fn run_sequence(
    ws: &Workspace,
    names: &[String],
    opts: &RunOpts,
    sig: &AtomicUsize,
) -> Result<i32> {
    // Resolve everything up-front so a typo doesn't run half a sequence.
    let mut order: Vec<Unit> = Vec::new();
    for n in names {
        let root = unit(ws, n, &[])?;
        let (deps, _) = plan(ws, vec![root.clone()])?;
        // A task named twice runs twice; a shared dependency runs once.
        for d in deps {
            if !order.iter().any(|o| o.key() == d.key()) {
                order.push(d);
            }
        }
        order.push(root);
    }
    run_units(&order, opts, sig)
}

/// Parallel; first failure terminates the siblings.
pub fn run_parallel(
    ws: &Workspace,
    names: &[String],
    opts: &RunOpts,
    sig: &AtomicUsize,
) -> Result<i32> {
    let roots: Vec<Unit> = names
        .iter()
        .map(|n| unit(ws, n, &[]))
        .collect::<Result<_>>()?;
    let (deps, roots) = plan(ws, roots)?;
    let code = run_units(&deps, opts, sig)?;
    if code != 0 {
        return Ok(code);
    }
    if opts.dry_run {
        return run_units(&roots, opts, sig);
    }
    let mut running = Vec::new();
    for (i, u) in roots.iter().enumerate() {
        match spawn(u, opts, Mode::Prefixed(i)) {
            Ok(r) => running.push(r),
            Err(e) => {
                eprintln!("[fsr] {e:#}");
                #[cfg(unix)]
                for r in &running {
                    send(r.child.id(), nix::libc::SIGTERM, true);
                }
                wait_all(running, true, sig, opts);
                return Ok(1);
            }
        }
    }
    Ok(wait_all(running, true, sig, opts))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::Project;

    #[test]
    fn command_line_rules() {
        let me = Path::new("/usr/bin/fsr");
        let s = |kind: &str, full: &str| Script {
            lang: None,
            env: vec![],
            kind: kind.into(),
            full: full.into(),
        };
        assert_eq!(command_line(&s("fsr", "run x"), me), "/usr/bin/fsr run x");
        assert_eq!(
            command_line(&s("yarn", "fsr run x"), me),
            "/usr/bin/fsr run x"
        );
        assert_eq!(
            command_line(&s("yarn", "fsrx build"), me),
            "yarn fsrx build"
        );
        assert_eq!(command_line(&s("echo", "hi"), me), "echo hi");
        assert_eq!(
            command_line(&s("fsr", ""), Path::new("/a b/fsr")),
            "'/a b/fsr'"
        );
        assert_eq!(
            command_line(&s("pwd", "\nX=1\necho hi"), me),
            "pwd \nX=1\necho hi",
            "later lines are passed through untouched"
        );
    }

    fn workspace(md: &str) -> (tempfile::TempDir, Workspace) {
        let d = tempfile::tempdir().unwrap();
        std::fs::write(d.path().join("fscripts.md"), md).unwrap();
        let p = Project::load(d.path(), None).unwrap().unwrap();
        (d, Workspace::new(p, None))
    }

    fn names(units: &[Unit]) -> Vec<&str> {
        units.iter().map(|u| u.task.name.as_str()).collect()
    }

    const DEPS: &str = "# G\n\n## a\n\nrequires: b, c\n\n```bash\necho a\n```\n\n## b\n\nrequires: c\n\n```bash\necho b\n```\n\n## c\n\n```bash\necho c\n```\n\n## loop1\n\nrequires: loop2\n\n```bash\necho\n```\n\n## loop2\n\nrequires: loop1\n\n```bash\necho\n```\n\n## typo\n\nrequires: nope\n\n```bash\necho\n```\n";

    #[test]
    fn dependencies_run_once_and_first() {
        let (_d, ws) = workspace(DEPS);
        let (deps, roots) = plan(&ws, vec![unit(&ws, "a", &[]).unwrap()]).unwrap();
        assert_eq!(names(&deps), ["c", "b"]);
        assert_eq!(names(&roots), ["a"]);
        let both = vec![unit(&ws, "a", &[]).unwrap(), unit(&ws, "b", &[]).unwrap()];
        let (deps, roots) = plan(&ws, both).unwrap();
        assert_eq!(names(&deps), ["c", "b"]);
        assert_eq!(
            names(&roots),
            ["a"],
            "a requested task that is a dependency runs once"
        );
    }

    #[test]
    fn dependency_loops_and_typos_are_errors() {
        let (_d, ws) = workspace(DEPS);
        let e = plan(&ws, vec![unit(&ws, "loop1", &[]).unwrap()]).unwrap_err();
        assert!(
            e.to_string().contains("in a loop: loop1 → loop2 → loop1"),
            "{e}"
        );
        let e = plan(&ws, vec![unit(&ws, "typo", &[]).unwrap()]).unwrap_err();
        assert!(e.to_string().contains("task 'typo' requires 'nope'"), "{e}");
    }
}
