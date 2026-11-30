use anyhow::{Context, Result};
use clap::{CommandFactory, Parser, Subcommand};
use fsr::project::{self, Project, Workspace};
use fsr::{cache::Cache, encryption, env::get_env_arg, parse, picker, release, runner, toc};
use std::io::IsTerminal;
use std::path::PathBuf;
use std::process::ExitCode;

#[derive(Parser)]
#[command(
    name = "fsr",
    version,
    about = "Runs the fscripts.md file",
    after_help = "Global: --env <name> | -e <name> | --prod | --dev | --allow-plugins\nTasks: fsr run <task> [args…] passes the arguments on as $1, $@ (put them after -- when they look like fsr flags)\nDocs: https://fscr.one/docs/",
    disable_version_flag = true
)]
struct Cli {
    /// Print version (`fsr -v`, same as the Node CLI; `-V` still works)
    #[arg(
        short = 'v',
        short_alias = 'V',
        long = "version",
        action = clap::ArgAction::Version
    )]
    show_version: (),
    /// SessionStart hook entry point written by `fsr agents install`. A flag,
    /// so fsr releases without it exit with a usage error instead of running
    /// a task named `agents`.
    #[arg(long = "agents-hook", hide = true)]
    agents_hook: bool,
    /// The same, for `fsr agents install --global`: quiet where the project's
    /// own hook already shows the summary.
    #[arg(long = "agents-hook-global", hide = true)]
    agents_hook_global: bool,
    #[command(subcommand)]
    cmd: Option<Cmd>,
}

#[derive(Subcommand)]
enum Cmd {
    /// Choose a category then a task to run interactively
    Start,
    /// Create fscripts.md: a starter, or an import of package.json scripts, a justfile, a Makefile or a Taskfile
    Init {
        /// Import this file instead of looking for one
        #[arg(long)]
        from: Option<PathBuf>,
        /// Write the starter file even when there is something to import
        #[arg(long)]
        starter: bool,
        /// Overwrite an existing fscripts.md without asking
        #[arg(short, long)]
        yes: bool,
    },
    /// Select any task with fuzzy search (prints the list when not a TTY or with --plain)
    List {
        #[arg(long)]
        plain: bool,
        /// Print every task as JSON (for editors, agents and CI)
        #[arg(long)]
        json: bool,
        /// Also list the tasks of fscripts.md files in subfolders
        #[arg(long)]
        nested: bool,
    },
    /// Choose a script from package.json and run it with yarn
    Scripts {
        #[arg(long)]
        plain: bool,
    },
    /// Run a task by name; words after the name are its arguments ($1, $@)
    Run {
        task: String,
        /// Print the command, folder and environment instead of running
        #[arg(long)]
        dry_run: bool,
        /// Run again whenever a watched file changes
        #[arg(long)]
        watch: bool,
        /// Run even when the task's `sources:` did not change
        #[arg(long)]
        force: bool,
        /// Arguments for the task
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        args: Vec<String>,
    },
    /// Run a set of tasks sequentially (stops at the first failure)
    #[command(name = "run-s")]
    RunS {
        tasks: Vec<String>,
        #[arg(long)]
        dry_run: bool,
        #[arg(long)]
        force: bool,
    },
    /// Run tasks in parallel (a failure stops the others)
    #[command(name = "run-p")]
    RunP {
        tasks: Vec<String>,
        #[arg(long)]
        dry_run: bool,
        #[arg(long)]
        force: bool,
    },
    /// Create a new branch — prevents working directly on Development
    Branch,
    /// Group changes into Conventional Commits with Claude and update CHANGELOG.md
    /// (manual message when ANTHROPIC_API_KEY is not set)
    Commit {
        /// Include all untracked files and accept the proposal without prompting
        #[arg(short, long)]
        yes: bool,
    },
    /// Upgrade all packages except those listed in 'ignore-upgrade'
    Upgrade,
    /// Update fsr itself to the latest GitHub release
    #[command(name = "self-update", visible_alias = "update")]
    SelfUpdate {
        /// Skip the confirmation prompt
        #[arg(short, long)]
        yes: bool,
    },
    /// Bump the version in package.json
    Bump {
        #[arg(long = "type")]
        kind: Option<String>,
        #[arg(long)]
        skip_git: bool,
    },
    /// Encrypt a file to <file>.encrypted (prompts for a file when omitted on a terminal)
    Encrypt {
        file: Option<PathBuf>,
        #[arg(short, long)]
        yes: bool,
    },
    /// Decrypt any encrypted file (strips .encrypted if present, else in place)
    Decrypt {
        file: Option<PathBuf>,
        /// Write the decrypted output here instead
        #[arg(short, long)]
        out: Option<PathBuf>,
        #[arg(short, long)]
        yes: bool,
    },
    /// Encrypt or decrypt package.json fscripts.encryptedFiles
    Encryption {
        /// encrypt | decrypt (prompted when omitted)
        direction: Option<String>,
        #[arg(short, long)]
        yes: bool,
    },
    /// Clear recent task history
    Clear,
    /// Create fscripts.md from the scripts in package.json
    Generate {
        #[arg(short, long)]
        yes: bool,
    },
    /// Regenerate the Table of Contents in fscripts.md (or the given file)
    Toc { file: Option<PathBuf> },
    /// Pick a markdown file and generate its Table of Contents
    #[command(name = "toc-file")]
    TocFile,
    /// Run diagnostics and check system health
    Doctor {
        /// Auto-fix issues when possible
        #[arg(short, long)]
        fix: bool,
        /// Output results as JSON
        #[arg(long)]
        json: bool,
        /// Show check ids, paths, and versions
        #[arg(long)]
        verbose: bool,
    },
    /// Manage shell tab completions
    Completion {
        /// install | uninstall | status | generate, or a shell name to print its script
        action: Option<String>,
        /// Target shell (bash, zsh, fish, powershell)
        #[arg(short, long)]
        shell: Option<String>,
        /// Reinstall even when a completion block is already present
        #[arg(short, long)]
        force: bool,
        #[arg(short, long)]
        yes: bool,
    },
    /// Deploy to a specific surge domain (built-in deployment plugin)
    #[command(visible_alias = "ship", visible_alias = "publish")]
    Deploy {
        /// Location of files to publish
        #[arg(long)]
        files: Option<String>,
        /// What is the surge.sh subdomain
        #[arg(long)]
        subdomain: Option<String>,
    },
    /// View deployment history
    #[command(name = "deploy-history")]
    DeployHistory,
    /// Control task notifications (built-in task-notifier plugin)
    Notify {
        #[arg(short, long)]
        enable: bool,
        #[arg(short, long)]
        disable: bool,
        #[arg(short, long)]
        status: bool,
    },
    /// Let AI coding agents (Claude Code, Codex, Grok…) read fscripts.md and its # Agent Guide
    Agents {
        /// install | uninstall | status | summary (status, then an offer to install, when omitted)
        action: Option<String>,
        /// Also write GEMINI.md for Gemini CLI
        #[arg(long)]
        gemini: bool,
        /// Don't add the Claude Code SessionStart hook to .claude/settings.json
        #[arg(long)]
        no_hook: bool,
        /// With `summary`: print the SessionStart hook JSON
        #[arg(long)]
        hook: bool,
        /// Install without asking (bare `fsr agents` on a terminal)
        #[arg(short, long)]
        yes: bool,
        /// Only the Claude Code hook, in your user settings (~/.claude/settings.json): every project with an fscripts.md
        #[arg(long)]
        global: bool,
    },
    /// Install a shell greeting that reminds you to run fsr when fscripts.md is present
    Greet {
        /// install | uninstall | status
        action: Option<String>,
        /// Target shell (bash or zsh)
        #[arg(short, long)]
        shell: Option<String>,
        #[arg(long)]
        force: bool,
        #[arg(short, long)]
        yes: bool,
    },
    /// Publish the package to npm (lib/release/publish.js). `fsr publish` is surge deploy.
    #[command(name = "npm-publish")]
    NpmPublish {
        /// dist-tag (prompted when omitted)
        #[arg(long)]
        tag: Option<String>,
        #[arg(short, long)]
        yes: bool,
    },
    /// List all installed plugins (local .fsr/plugins and npm fscr-plugin-*)
    Plugins {
        /// trust | untrust | status: whether this folder's plugins may run
        action: Option<String>,
    },
    /// Run a runnable plugin by name
    Plugin { name: String },
    /// Plugin command, or bare task shorthand (`fsr build` = `fsr run build`)
    #[command(external_subcommand)]
    External(Vec<String>),
}

fn main() -> ExitCode {
    fsr::doctor::mark_start();
    match real_main() {
        Ok(code) => ExitCode::from(code.clamp(0, 255) as u8),
        Err(e) => {
            let msg = format!("{e:#}");
            if msg.contains("not a terminal") {
                // dialoguer's error for a prompt nobody can answer.
                eprintln!(
                    "\x1b[1;31merror:\x1b[0m this command asks a question and there is no terminal to answer it. Pass the answer as an option (see `--help`; many commands take --yes)."
                );
            } else {
                eprintln!("\x1b[1;31merror:\x1b[0m {msg}");
            }
            ExitCode::from(1)
        }
    }
}

fn tty() -> bool {
    std::io::stdin().is_terminal() && std::io::stdout().is_terminal()
}

/// Remove `flag` from the arguments before a bare `--`; true when it was there.
fn take_flag(args: &mut Vec<String>, flag: &str) -> bool {
    let end = args.iter().position(|a| a == "--").unwrap_or(args.len());
    match args[..end].iter().position(|a| a == flag) {
        Some(i) => {
            args.remove(i);
            true
        }
        None => false,
    }
}

/// One line per task: `  name [env:x]  first line of the description`.
fn print_tasks(parsed: &parse::Parsed, prefix: &str, show_env: bool) {
    for c in &parsed.categories {
        println!("# {}{}", prefix, c.name);
        for t in &c.tasks {
            let env = t
                .env
                .as_deref()
                .filter(|_| show_env)
                .map(|e| format!(" [env:{e}]"))
                .unwrap_or_default();
            println!(
                "  {}{}{}  {}",
                prefix,
                t.name,
                env,
                t.description.lines().next().unwrap_or("")
            );
        }
    }
}

fn task_json(t: &parse::Task, prefix: &str) -> serde_json::Value {
    let name = format!("{prefix}{}", t.name);
    serde_json::json!({
        "name": name,
        "group": t.category,
        "description": t.description,
        "env": t.env,
        "language": t.lang.clone().unwrap_or_else(|| "sh".into()),
        "requires": t.requires,
        "dir": t.dir,
        "args": t.args.iter().map(|a| serde_json::json!({
            "name": a.name, "default": a.default, "required": a.default.is_none(),
        })).collect::<Vec<_>>(),
        "sources": t.sources,
        "generates": t.generates,
        "line": t.line,
        "run": format!("fsr run {name}"),
    })
}

/// `fsr list --json`: everything an editor, an agent or CI needs to know
/// about the tasks, without parsing Markdown.
fn list_json(ws: &Workspace, profile: Option<&str>, nested: bool) -> Result<serde_json::Value> {
    let main = &ws.main;
    let mut tasks: Vec<serde_json::Value> = main
        .parsed
        .all_tasks
        .iter()
        .map(|t| task_json(t, ""))
        .collect();
    let mut files = vec![serde_json::json!(main.file())];
    if nested {
        for dir in project::nested(&main.root) {
            if let Some(p) = Project::load(&main.root.join(&dir), profile)? {
                let prefix = format!("{}/", dir.to_string_lossy().replace('\\', "/"));
                tasks.extend(p.parsed.all_tasks.iter().map(|t| task_json(t, &prefix)));
                files.push(serde_json::json!(p.file()));
            }
        }
    }
    Ok(serde_json::json!({
        "file": main.file(),
        "root": main.root,
        "files": files,
        "env": profile,
        "profiles": main.profiles(),
        "variables": main.parsed.vars.iter().map(|(k, _)| k).collect::<Vec<_>>(),
        "groups": main.parsed.categories.iter().map(|c| serde_json::json!({
            "name": c.name,
            "description": c.description,
            "tasks": c.tasks.iter().map(|t| &t.name).collect::<Vec<_>>(),
        })).collect::<Vec<_>>(),
        "tasks": tasks,
        "warnings": parse::lint(&main.all),
    }))
}

/// What `fsr list` says when there is nothing to list.
fn explain_empty(p: &Project, profile: Option<&str>) {
    if !p.parsed.all_tasks.is_empty() {
        return;
    }
    match profile {
        Some(e) if !p.all.all_tasks.is_empty() => {
            let known = p.profiles();
            eprintln!(
                "No tasks are tagged for env '{e}'. Profiles in this file: {}.",
                if known.is_empty() {
                    "none".to_string()
                } else {
                    known.join(", ")
                }
            );
        }
        _ => eprintln!(
            "fscripts.md has no tasks yet. Add a `## task-name` heading with a code block under it, or run `fsr init --yes` for a starter."
        ),
    }
}

fn real_main() -> Result<i32> {
    let argv: Vec<String> = std::env::args().collect();
    // Like index.js: --env/-e/--prod/--dev may appear anywhere.
    let (profile, mut rest) = get_env_arg(&argv[1..]);
    let allow_plugins = take_flag(&mut rest, "--allow-plugins");
    let cli = Cli::parse_from(std::iter::once(argv[0].clone()).chain(rest));
    let cwd = std::env::current_dir()?;
    if cli.agents_hook || cli.agents_hook_global {
        let scope = if cli.agents_hook_global {
            fsr::agents::hook::Scope::User
        } else {
            fsr::agents::hook::Scope::Project
        };
        return fsr::agents::hook_entry(&cwd, scope);
    }
    let cache = Cache::new(fsr::cache::default_dir());
    // Tasks, plugins and recent history belong to the folder that holds
    // fscripts.md: this one, or the nearest parent that has it.
    let root = project::discover(&cwd);
    let base = root.clone().unwrap_or_else(|| cwd.clone());
    let start_host = |quiet: bool| {
        fsr::plugins::gate(&base, allow_plugins, tty() && !quiet);
        fsr::plugins::Host::start(&base)
    };
    // One Node host per run: the menu reuses it instead of a separate `list` spawn.
    let mut pre_host: Option<Result<Option<fsr::plugins::Host>>> = None;
    let cmd = match cli.cmd {
        Some(c) => c,
        None if !tty() => Cmd::List {
            plain: true,
            json: false,
            nested: false,
        },
        None => match {
            let h = start_host(false);
            let listing = match &h {
                Ok(Some(h)) => h.listing.clone(),
                _ => Default::default(),
            };
            pre_host = Some(h);
            let builtin = fsr::ui::menu::MenuItem {
                name: "plugin:deployment".into(),
                message: "Deploy your application to various environments".into(),
            };
            let extra = std::iter::once(builtin)
                .chain(listing.plugins.iter().filter(|p| p.runnable).map(|p| {
                    fsr::ui::menu::MenuItem {
                        name: format!("plugin:{}", p.name),
                        message: p.description.clone(),
                    }
                }))
                .collect();
            picker::pick_command(extra)?
        }
        .as_deref()
        {
            None => {
                fsr::ui::log("See you soon!");
                return Ok(0);
            }
            Some("start") => Cmd::Start,
            Some("scripts") => Cmd::Scripts { plain: false },
            Some("list" | "run") => Cmd::List {
                plain: false,
                json: false,
                nested: false,
            },
            Some("init") => Cmd::Init {
                from: None,
                starter: false,
                yes: false,
            },
            Some("upgrade") => Cmd::Upgrade,
            Some("bump") => Cmd::Bump {
                kind: None,
                skip_git: false,
            },
            Some("encryption") => Cmd::Encryption {
                direction: None,
                yes: false,
            },
            Some("generate") => Cmd::Generate { yes: false },
            Some("toc") => Cmd::Toc { file: None },
            Some("toc-file") => Cmd::TocFile,
            Some("doctor") => Cmd::Doctor {
                fix: false,
                json: false,
                verbose: false,
            },
            Some("completion") => Cmd::Completion {
                action: None,
                shell: None,
                force: false,
                yes: false,
            },
            Some("plugins") => Cmd::Plugins { action: None },
            Some("agents") => Cmd::Agents {
                action: None,
                gemini: false,
                no_hook: false,
                hook: false,
                yes: false,
                global: false,
            },
            Some("greet") => Cmd::Greet {
                action: None,
                shell: None,
                force: false,
                yes: false,
            },
            Some(p) if p.starts_with("plugin:") => Cmd::Plugin {
                name: p["plugin:".len()..].to_string(),
            },
            Some(other) => {
                eprintln!(
                    "'{other}' needs arguments: run it as `fsr {other} …` (see `fsr {other} --help`)."
                );
                return Ok(1);
            }
        },
    };
    let mut _host_keep = None;
    let notifier: std::sync::Arc<dyn runner::Hooks> =
        std::sync::Arc::new(fsr::builtins::Notifier::new(&cache));
    let mut hooks: runner::HookList = vec![notifier.clone()];
    let machine_output = matches!(cmd, Cmd::List { json: true, .. });
    let host_hooks: runner::HookList = if matches!(
        cmd,
        Cmd::Start
            | Cmd::List { .. }
            | Cmd::Scripts { .. }
            | Cmd::Run { .. }
            | Cmd::RunS { .. }
            | Cmd::RunP { .. }
            | Cmd::External(_)
    ) && !machine_output
    {
        match pre_host.take().unwrap_or_else(|| start_host(false)) {
            Ok(Some(h)) => {
                let h = std::sync::Arc::new(h);
                _host_keep = Some(h.listing.clone());
                vec![h as std::sync::Arc<dyn runner::Hooks>]
            }
            Ok(None) => Vec::new(),
            Err(e) => {
                eprintln!("[fsr] plugins disabled: {e:#}");
                Vec::new()
            }
        }
    } else {
        Vec::new()
    };
    hooks.extend(host_hooks);
    // Built-in plugin commands fire hooks like loader.js registerPluginCommands.
    let with_hooks = |name: &str, f: &dyn Fn() -> Result<i32>| -> Result<i32> {
        let t = std::time::Instant::now();
        notifier.fire(
            "pre-task",
            serde_json::json!({"taskName": name, "command": name}),
        );
        match f() {
            Ok(code) => {
                let d = serde_json::json!({"taskName": name, "command": name, "duration": t.elapsed().as_millis() as u64, "success": true});
                notifier.fire("post-task", d.clone());
                notifier.fire("post-command", d);
                Ok(code)
            }
            Err(e) => {
                notifier.fire("task-error", serde_json::json!({"taskName": name, "command": name, "duration": t.elapsed().as_millis() as u64, "error": format!("{e:#}")}));
                Err(e)
            }
        }
    };
    let opts = runner::RunOpts {
        invocation_dir: cwd.clone(),
        self_exe: std::env::current_exe().unwrap_or_else(|_| "fsr".into()),
        profile: profile.clone(),
        quiet: false,
        hooks,
        dry_run: false,
        force: false,
        fancy: fsr::ui::fancy(),
    };
    let load = || -> Result<Workspace> {
        let root = root.clone().context(project::MISSING)?;
        if root != cwd && !machine_output {
            eprintln!(
                "\x1b[90m(using {})\x1b[0m",
                root.join(project::FILE).display()
            );
        }
        let p = Project::load(&root, profile.as_deref())?.context(project::MISSING)?;
        Ok(Workspace::new(p, profile.clone()))
    };
    let sig = runner::install_signal_flag();
    let pick_and_run = |by_category: bool| -> Result<i32> {
        let ws = load()?;
        explain_empty(&ws.main, profile.as_deref());
        if ws.main.parsed.all_tasks.is_empty() {
            return Ok(0);
        }
        let recent = picker::recent(&cache, &ws.main.file()).unwrap_or_default();
        let opts_recent = picker::recent_options(&cache, &recent);
        let Some(name) = picker::pick_task(&ws.main.parsed, &opts_recent, by_category)? else {
            fsr::ui::log("See you soon!");
            return Ok(0);
        };
        let _ = picker::remember(&cache, &name);
        runner::run_one(&ws, &name, &[], &opts, &sig)
    };
    // `fsr run t`, and the bare `fsr t` shorthand.
    let run_task = |name: &str, args: &[String], dry_run: bool, watch: bool, force: bool| {
        let ws = load()?;
        let opts = runner::RunOpts {
            dry_run,
            force,
            ..opts.clone()
        };
        if watch && !dry_run {
            return fsr::watch::watch(&ws, name, args, &opts, &sig);
        }
        runner::run_one(&ws, name, args, &opts, &sig)
    };
    match cmd {
        Cmd::Start if !tty() => {
            let ws = load()?;
            explain_empty(&ws.main, profile.as_deref());
            print_tasks(&ws.main.parsed, "", false);
            Ok(0)
        }
        Cmd::Start => pick_and_run(true),
        Cmd::List {
            json: true, nested, ..
        } => {
            let ws = load()?;
            let body = list_json(&ws, profile.as_deref(), nested)?;
            println!("{}", serde_json::to_string_pretty(&body)?);
            Ok(0)
        }
        Cmd::List { plain, nested, .. } if !plain && !nested && tty() => pick_and_run(false),
        Cmd::List { nested, .. } => {
            let ws = load()?;
            explain_empty(&ws.main, profile.as_deref());
            print_tasks(&ws.main.parsed, "", true);
            if nested {
                for dir in project::nested(&ws.main.root) {
                    if let Some(p) = Project::load(&ws.main.root.join(&dir), profile.as_deref())? {
                        let prefix = format!("{}/", dir.to_string_lossy().replace('\\', "/"));
                        print_tasks(&p.parsed, &prefix, true);
                    }
                }
            }
            for w in parse::lint(&ws.main.all) {
                eprintln!("\x1b[33mwarning:\x1b[0m {w}");
            }
            Ok(0)
        }
        Cmd::Init { from, starter, yes } => {
            fsr::import::cmd_init(&cwd, from.as_deref(), starter, yes).map(|_| 0)
        }
        Cmd::Scripts { plain } => {
            let scripts = toc::package_scripts(&cwd)?;
            if plain || !tty() {
                for (k, v) in scripts {
                    println!("  {k}  {v}");
                }
                return Ok(0);
            }
            let Some(name) = picker::pick_package_script(&scripts)? else {
                return Ok(0);
            };
            // Run it the way the project's own package manager would.
            let script = match fsr::doctor::package_manager(&cwd) {
                "npm" => format!("npm run {name}"),
                "bun" => format!("bun run {name}"),
                pm => format!("{pm} {name}"),
            };
            let t = parse::Task {
                name: name.clone(),
                script,
                lang: Some("bash".into()),
                flags: vec!["noerrexit".into()],
                ..Default::default()
            };
            let parsed = parse::Parsed {
                all_tasks: vec![t],
                ..Default::default()
            };
            let ws = Workspace::new(
                Project {
                    root: cwd.clone(),
                    all: parsed.clone(),
                    parsed,
                    dotenv: Vec::new(),
                },
                None,
            );
            runner::run_one(&ws, &name, &[], &opts, &sig)
        }
        Cmd::Run {
            task,
            dry_run,
            watch,
            force,
            args,
        } => run_task(&task, &args, dry_run, watch, force),
        Cmd::RunS {
            tasks,
            dry_run,
            force,
        } => runner::run_sequence(
            &load()?,
            &tasks,
            &runner::RunOpts {
                dry_run,
                force,
                ..opts.clone()
            },
            &sig,
        ),
        Cmd::RunP {
            tasks,
            dry_run,
            force,
        } => runner::run_parallel(
            &load()?,
            &tasks,
            &runner::RunOpts {
                dry_run,
                force,
                ..opts.clone()
            },
            &sig,
        ),
        Cmd::Branch => release::cmd_branch(&cwd).map(|_| 0),
        Cmd::Commit { yes } => release::cmd_commit(&cwd, yes).map(|_| 0),
        Cmd::Upgrade => release::cmd_upgrade(&cwd).map(|_| 0),
        Cmd::SelfUpdate { yes } => fsr::selfupdate::cmd_selfupdate(yes),
        Cmd::Bump { kind, skip_git } => release::cmd_bump(&cwd, kind, skip_git).map(|_| 0),
        Cmd::Encrypt { file, yes } => {
            let Some(file) = resolve_file(&cwd, file, "encrypt")? else {
                println!("Cancelled — no file selected.");
                return Ok(0);
            };
            encryption::cmd_encrypt(&file, yes).map(|_| 0)
        }
        Cmd::Decrypt { file, out, yes } => {
            let Some(file) = resolve_file(&cwd, file, "decrypt")? else {
                println!("Cancelled — no file selected.");
                return Ok(0);
            };
            encryption::cmd_decrypt(&file, out.as_deref(), yes).map(|_| 0)
        }
        Cmd::Encryption { direction, yes } => {
            encryption::cmd_encryption(&cwd, direction.as_deref(), yes).map(|_| 0)
        }
        Cmd::Clear => picker::clear_recent(&cache).map(|_| 0),
        Cmd::Generate { yes } => toc::cmd_generate(&cwd, yes).map(|_| 0),
        Cmd::Toc { file } => {
            toc::cmd_toc(&file.unwrap_or_else(|| base.join(project::FILE))).map(|ok| i32::from(!ok))
        }
        Cmd::TocFile if !tty() => {
            anyhow::bail!(
                "`fsr toc-file` opens a file picker and needs a terminal. Pass the file instead: `fsr toc <file.md>`."
            )
        }
        Cmd::TocFile => match picker::pick_markdown(&cwd)? {
            Some(f) => toc::cmd_toc(&f).map(|ok| i32::from(!ok)),
            None => {
                println!("Cancelled — no markdown file selected.");
                Ok(0)
            }
        },
        Cmd::Doctor { fix, json, verbose } => {
            fsr::doctor::cmd_doctor(&cwd, &cache, fix, json, verbose)
        }
        Cmd::Plugins { action: Some(a) } => fsr::plugins::cmd_trust(&base, &a),
        Cmd::Plugins { action: None } => {
            fsr::plugins::gate(&base, allow_plugins, tty());
            cmd_plugins(&base)
        }
        Cmd::Plugin { name } if name == "deployment" => {
            with_hooks("deployment", &|| fsr::builtins::run_deployment(&cwd))
        }
        Cmd::Plugin { name } => {
            fsr::plugins::gate(&base, allow_plugins, tty());
            fsr::plugins::run_plugin(&base, &name)
        }
        Cmd::Deploy { files, subdomain } => with_hooks("deploy", &|| {
            fsr::builtins::cmd_deploy(&cwd, files.as_deref(), subdomain.as_deref())
        }),
        Cmd::DeployHistory => with_hooks("deploy-history", &|| {
            fsr::builtins::cmd_deploy_history(&cwd)
        }),
        Cmd::Notify {
            enable,
            disable,
            status,
        } => with_hooks("notify", &|| {
            fsr::builtins::cmd_notify(&cache, enable, disable, status).map(|_| 0)
        }),
        Cmd::Greet {
            action,
            shell,
            force,
            yes,
        } => fsr::builtins::cmd_greet(action.as_deref(), shell, force, yes),
        Cmd::Agents {
            action,
            gemini,
            no_hook,
            hook,
            yes,
            global,
        } => fsr::agents::cmd_agents(
            &cwd,
            action.as_deref(),
            &fsr::agents::Opts {
                gemini,
                no_hook,
                hook,
                yes,
                global,
            },
            tty(),
        ),
        Cmd::NpmPublish { tag, yes } => fsr::builtins::cmd_publish(&cwd, tag, yes),
        Cmd::External(args) => {
            let name = &args[0];
            let listing = _host_keep.clone().unwrap_or_default();
            if let Some(c) = listing
                .commands
                .iter()
                .find(|c| &c.name == name || c.aliases.contains(name))
            {
                drop(opts); // stop the hook host; the command host fires its own hooks
                return fsr::plugins::run_command(
                    &base,
                    &c.name,
                    &fsr::plugins::argv_json(c, &args[1..]),
                );
            }
            // `fsr build --dry-run a b`: fsr's own flags come first, like `fsr run`.
            let mut rest = args[1..].to_vec();
            let mut flag = |f: &str| {
                let lead = rest
                    .iter()
                    .take_while(|a| ["--dry-run", "--watch", "--force"].contains(&a.as_str()))
                    .count();
                match rest[..lead].iter().position(|a| a == f) {
                    Some(i) => {
                        rest.remove(i);
                        true
                    }
                    None => false,
                }
            };
            let (dry_run, watch, force) = (flag("--dry-run"), flag("--watch"), flag("--force"));
            if rest.first().is_some_and(|a| a == "--") {
                rest.remove(0);
            }
            run_task(name, &rest, dry_run, watch, force)
        }
        Cmd::Completion {
            action,
            shell,
            force,
            yes,
        } => fsr::completions::cmd_completion(
            action.as_deref(),
            shell.as_deref(),
            force,
            yes,
            tty(),
            completion_script,
        ),
    }
}

/// A path argument, or the file picker on a terminal. `Ok(None)` is cancel.
fn resolve_file(
    cwd: &std::path::Path,
    file: Option<PathBuf>,
    what: &str,
) -> Result<Option<PathBuf>> {
    if let Some(f) = file {
        return Ok(Some(f));
    }
    if !tty() {
        anyhow::bail!("pass a file to {what} (no terminal for the file picker)");
    }
    picker::pick_file(cwd)
}

fn completion_script(shell: &str) -> Result<String> {
    let sh = match shell {
        "bash" => clap_complete::Shell::Bash,
        "zsh" => clap_complete::Shell::Zsh,
        "fish" => clap_complete::Shell::Fish,
        "powershell" | "pwsh" => clap_complete::Shell::PowerShell,
        "elvish" => clap_complete::Shell::Elvish,
        other => anyhow::bail!("unknown shell '{other}' (bash, zsh, fish, powershell, elvish)"),
    };
    let mut buf = Vec::new();
    clap_complete::generate(sh, &mut Cli::command(), "fsr", &mut buf);
    String::from_utf8(buf).context("completion script is not utf-8")
}

fn cmd_plugins(cwd: &std::path::Path) -> Result<i32> {
    let l = fsr::plugins::list(cwd)?;
    // Built-ins first (loader.js loads lib/plugins/* before local/npm).
    let b = |n: &str, d: &str| (n.to_string(), d.to_string(), "builtin".to_string());
    let mut all: Vec<(String, String, String)> = vec![
        b(
            "deployment",
            "Deploy your application to various environments",
        ),
        b("deploy", "Deploy to a specific surge domain"),
        b("deploy-history", "View deployment history"),
        b("notify", "Control task notifications"),
    ];
    all.extend(
        l.plugins
            .iter()
            .filter(|p| p.runnable)
            .map(|p| (p.name.clone(), p.description.clone(), p.source.clone())),
    );
    for c in &l.commands {
        if !all.iter().any(|a| a.0 == c.name) {
            let src = l
                .plugins
                .iter()
                .find(|p| p.name == c.plugin)
                .map(|p| p.source.clone())
                .unwrap_or_default();
            all.push((c.name.clone(), c.description.clone(), src));
        }
    }
    let log = |m: &str| {
        println!(
            "\x1b[90m{}\x1b[39m \x1b[90;1m[LOG]\x1b[0m {m}",
            chrono::Local::now().format("%H:%M:%S")
        )
    };
    if all.is_empty() {
        log("\x1b[33mNo plugins found.\x1b[39m");
        return Ok(0);
    }
    log(&format!(
        "\x1b[1m\nInstalled plugins ({}):\x1b[22m",
        all.len()
    ));
    log(&format!("\x1b[2m{}\x1b[22m", "─".repeat(60)));
    for (name, desc, src) in &all {
        let badge = match src.as_str() {
            "npm" => "\x1b[34m[npm]\x1b[39m",
            "local" => "\x1b[32m[local]\x1b[39m",
            _ => "\x1b[2m[builtin]\x1b[22m",
        };
        log(&format!(
            "  {badge} \x1b[1m{name}\x1b[22m  \x1b[2m{desc}\x1b[22m"
        ));
    }
    let npm = l.plugins.iter().filter(|p| p.source == "npm").count();
    if npm > 0 {
        log(&format!(
            "\x1b[2m\n{npm} npm plugin(s) discovered in node_modules.\x1b[22m"
        ));
    }
    log("");
    Ok(0)
}
