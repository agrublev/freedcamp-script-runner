use anyhow::{Context, Result};
use clap::{CommandFactory, Parser, Subcommand};
use fsr::ui::nav;
use fsr::{cache::Cache, encryption, env::get_env_arg, parse, picker, release, runner, toc};
use std::io::IsTerminal;
use std::path::PathBuf;
use std::process::ExitCode;

#[derive(Parser)]
#[command(
    name = "fsr",
    version,
    about = "Runs the fscripts.md file",
    after_help = "Global: --env <name> | -e <name> | --prod | --dev",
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
    /// Select any task with fuzzy search (prints the list when not a TTY or with --plain)
    List {
        #[arg(long)]
        plain: bool,
        /// Print the tasks as JSON (name, category, script, heading line)
        #[arg(long)]
        json: bool,
    },
    /// Choose a script from package.json and run it with yarn
    Scripts {
        #[arg(long)]
        plain: bool,
    },
    /// Run a specific task by name (extra args go to single-line tasks)
    Run {
        task: String,
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        args: Vec<String>,
    },
    /// Turn package.json scripts into fscripts.md (and optionally point the scripts at fsr)
    Init {
        /// Don't ask; only do what the flags say
        #[arg(short, long)]
        yes: bool,
        /// Rewrite package.json scripts to `fsr run <name>` (lifecycle scripts are kept)
        #[arg(long)]
        shims: bool,
        /// Don't add the "Run these tasks with fsr" footer
        #[arg(long)]
        no_footer: bool,
        /// Add a "tasks: fscripts.md" badge to the README
        #[arg(long)]
        badge: bool,
        /// Add fscr to devDependencies
        #[arg(long)]
        dev_dep: bool,
    },
    /// Add package.json scripts that fscripts.md is missing (--check: exit 1 instead, for CI)
    Sync {
        #[arg(long)]
        check: bool,
        #[arg(short, long)]
        yes: bool,
    },
    /// Serve fscripts.md tasks to AI agents over MCP (stdio)
    Mcp,
    /// Run a set of tasks sequentially (stops at the first failure)
    #[command(name = "run-s")]
    RunS { tasks: Vec<String> },
    /// Run tasks in parallel (a failure stops the others)
    #[command(name = "run-p")]
    RunP { tasks: Vec<String> },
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
    /// Generate a sample fscripts.md from package.json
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
    Plugins,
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
            eprintln!("\x1b[1;31merror:\x1b[0m {e:#}");
            ExitCode::from(1)
        }
    }
}

fn tty() -> bool {
    std::io::stdin().is_terminal() && std::io::stdout().is_terminal()
}

/// Runs passes until one does not end with a back navigation to the menu
/// (Esc on a screen opened from bare `fsr`, see [`nav`]). Each pass starts
/// from scratch: the menu is shown again with fresh state.
fn real_main() -> Result<i32> {
    loop {
        nav::begin_pass();
        let res = run_pass();
        // A picker ended by a signal: exit like a process killed by it.
        let sig = fsr::ui::interrupted();
        let code = match res {
            Ok(code) => code,
            // q / Ctrl+C on a question: stop like the old prompts did (exit 1)
            Err(e) if fsr::ui::prompt::is_quit(&e) => {
                if sig == 0 {
                    eprintln!("Cancelled.");
                }
                1
            }
            Err(e) => return Err(e),
        };
        if sig != 0 {
            return Ok(128 + sig as i32);
        }
        if !nav::going_back() {
            return Ok(code);
        }
        // The menu redraws over the screen just closed.
        fsr::ui::skip_next_padding();
    }
}

/// The signal flag, registered once per process (at the same point of the
/// first pass as before back navigation existed).
fn signal_flag() -> std::sync::Arc<std::sync::atomic::AtomicUsize> {
    static FLAG: std::sync::OnceLock<std::sync::Arc<std::sync::atomic::AtomicUsize>> =
        std::sync::OnceLock::new();
    FLAG.get_or_init(runner::install_signal_flag).clone()
}

fn run_pass() -> Result<i32> {
    let argv: Vec<String> = std::env::args().collect();
    // Like index.js: --env/-e/--prod/--dev may appear anywhere.
    let (profile, rest) = get_env_arg(&argv[1..]);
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
    // One Node host per run: the menu reuses it instead of a separate `list` spawn.
    let mut pre_host: Option<Result<Option<fsr::plugins::Host>>> = None;
    let cmd = match cli.cmd {
        Some(c) => c,
        None if !tty() => Cmd::List {
            plain: true,
            json: false,
        },
        None => match {
            if nav::first_pass() {
                fsr::adopt::nudge::maybe_nudge(&cwd, &cache)?;
            }
            let h = fsr::plugins::Host::start(&cwd);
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
            let ctx = picker::menu_context(&cwd, profile.as_deref());
            let choice = picker::pick_command(extra, &ctx)?;
            if let Some(c) = &choice {
                nav::chose(c);
            }
            choice
        }
        .as_deref()
        {
            None => {
                // No back from the top-level menu; silent only on a signal.
                nav::unless_back(|| fsr::ui::log("See you soon!"));
                return Ok(0);
            }
            Some("start") => Cmd::Start,
            Some("scripts") => Cmd::Scripts { plain: false },
            Some("list") => Cmd::List {
                plain: false,
                json: false,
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
            Some("plugins") => Cmd::Plugins,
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
                    "'{other}' needs arguments or is not available in the Rust build yet (see `fsr --help`)."
                );
                return Ok(1);
            }
        },
    };
    let mut _host_keep = None;
    let notifier: std::sync::Arc<dyn runner::Hooks> =
        std::sync::Arc::new(fsr::builtins::Notifier::new(&cache));
    let mut hooks: runner::HookList = vec![notifier.clone()];
    let host_hooks: runner::HookList = if matches!(
        cmd,
        Cmd::Start
            | Cmd::List { .. }
            | Cmd::Scripts { .. }
            | Cmd::Run { .. }
            | Cmd::RunS { .. }
            | Cmd::RunP { .. }
            | Cmd::External(_)
    ) {
        match pre_host
            .take()
            .unwrap_or_else(|| fsr::plugins::Host::start(&cwd))
        {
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
        cwd: cwd.clone(),
        self_exe: std::env::current_exe().unwrap_or_else(|_| "fsr".into()),
        profile: profile.clone(),
        quiet: false,
        hooks,
    };
    let load = || -> Result<parse::Parsed> {
        parse::parse_script_file(&cwd, profile.as_deref())?.context("No fscripts.md file found")
    };
    let sig = &signal_flag();
    // Pickers shown from here on (and the menu after a back navigation) end
    // on a signal instead of ignoring it.
    fsr::ui::watch_signals(sig.clone());
    let pick_and_run = |by_category: bool| -> Result<i32> {
        let p = load()?;
        let recent = picker::recent(&cache, &cwd.join("fscripts.md")).unwrap_or_default();
        let opts_recent = picker::recent_options(&cache, &recent);
        let Some(name) = picker::pick_task(&p, &opts_recent, by_category)? else {
            nav::unless_back(|| fsr::ui::log("See you soon!"));
            return Ok(0);
        };
        let _ = picker::remember(&cache, &name);
        runner::run_one(&p.all_tasks, &name, &opts, sig)
    };
    match cmd {
        Cmd::Start if !tty() => {
            for c in &load()?.categories {
                println!("# {}", c.name);
                for t in &c.tasks {
                    println!(
                        "  {}  {}",
                        t.name,
                        t.description.lines().next().unwrap_or("")
                    );
                }
            }
            Ok(0)
        }
        Cmd::Start => pick_and_run(true),
        Cmd::List { json: true, .. } => {
            let file = cwd.join("fscripts.md");
            let md = std::fs::read_to_string(&file).context("No fscripts.md file found")?;
            let all = parse::parse(parse::strip_toc(&md)).all_tasks;
            let mut v = fsr::adopt::listing::tasks_json(&file, &md, &all);
            if let (Some(e), Some(items)) = (&profile, v["tasks"].as_array_mut()) {
                items.retain(|t| t["env"].as_str() == Some(e.as_str()));
            }
            println!("{}", serde_json::to_string_pretty(&v)?);
            Ok(0)
        }
        Cmd::List { plain, .. } if !plain && tty() => pick_and_run(false),
        Cmd::List { .. } => {
            for c in &load()?.categories {
                println!("# {}", c.name);
                for t in &c.tasks {
                    let env = t
                        .env
                        .as_deref()
                        .map(|e| format!(" [env:{e}]"))
                        .unwrap_or_default();
                    println!(
                        "  {}{}  {}",
                        t.name,
                        env,
                        t.description.lines().next().unwrap_or("")
                    );
                }
            }
            Ok(0)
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
            let t = parse::Task {
                name: name.clone(),
                script: format!("yarn {name}"),
                lang: Some("bash".into()),
                ..Default::default()
            };
            runner::run_one(&[t], &name, &opts, sig)
        }
        Cmd::Run { task, args } => {
            let tasks = load()?.all_tasks;
            let t = runner::with_args(runner::find(&tasks, &task)?, &args)?;
            runner::run_one(&[t], &task, &opts, sig)
        }
        Cmd::Init {
            yes,
            shims,
            no_footer,
            badge,
            dev_dep,
        } => fsr::adopt::cmd_init(
            &cwd,
            &fsr::adopt::InitOpts {
                yes,
                shims,
                no_footer,
                badge,
                dev_dep,
            },
            tty(),
        ),
        Cmd::Sync { check, yes } => fsr::adopt::cmd_sync(&cwd, check, yes, tty()),
        Cmd::Mcp => fsr::mcp::cmd_mcp(&cwd),
        Cmd::RunS { tasks } => runner::run_sequence(&load()?.all_tasks, &tasks, &opts, sig),
        Cmd::RunP { tasks } => runner::run_parallel(&load()?.all_tasks, &tasks, &opts, sig),
        Cmd::Branch => release::cmd_branch(&cwd).map(|_| 0),
        Cmd::Commit { yes } => release::cmd_commit(&cwd, yes).map(|_| 0),
        Cmd::Upgrade => release::cmd_upgrade(&cwd).map(|_| 0),
        Cmd::SelfUpdate { yes } => fsr::selfupdate::cmd_selfupdate(yes),
        Cmd::Bump { kind, skip_git } => release::cmd_bump(&cwd, kind, skip_git).map(|_| 0),
        Cmd::Encrypt { file, yes } => {
            let Some(file) = resolve_file(&cwd, file, "encrypt")? else {
                nav::unless_back(|| println!("Cancelled — no file selected."));
                return Ok(0);
            };
            encryption::cmd_encrypt(&file, yes).map(|_| 0)
        }
        Cmd::Decrypt { file, out, yes } => {
            let Some(file) = resolve_file(&cwd, file, "decrypt")? else {
                nav::unless_back(|| println!("Cancelled — no file selected."));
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
            toc::cmd_toc(&file.unwrap_or_else(|| cwd.join("fscripts.md"))).map(|ok| i32::from(!ok))
        }
        Cmd::TocFile => match picker::pick_markdown(&cwd)? {
            Some(f) => toc::cmd_toc(&f).map(|ok| i32::from(!ok)),
            None => {
                nav::unless_back(|| println!("Cancelled — no markdown file selected."));
                Ok(0)
            }
        },
        Cmd::Doctor { fix, json, verbose } => {
            fsr::doctor::cmd_doctor(&cwd, &cache, fix, json, verbose)
        }
        Cmd::Plugins => cmd_plugins(&cwd),
        Cmd::Plugin { name } if name == "deployment" => {
            with_hooks("deployment", &|| fsr::builtins::run_deployment(&cwd))
        }
        Cmd::Plugin { name } => fsr::plugins::run_plugin(&cwd, &name),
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
                    &cwd,
                    &c.name,
                    &fsr::plugins::argv_json(c, &args[1..]),
                );
            }
            runner::run_one(&load()?.all_tasks, name, &opts, sig)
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
