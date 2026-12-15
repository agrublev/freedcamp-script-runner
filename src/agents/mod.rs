//! `fsr agents`: let AI coding agents (Claude Code, Codex, Grok, Gemini,
//! Cursor…) read fscripts.md. `install` adds an `# Agent Guide` section to
//! fscripts.md (commit, branch and PR rules), managed blocks in AGENTS.md and
//! CLAUDE.md (and GEMINI.md) that point agents there, and a Claude Code
//! SessionStart hook that shows a quick summary when a session opens.
//! `--global` instead puts only the hook in the user's Claude Code settings.
//! `status` is a dry run of `install`; `uninstall` removes only what fsr wrote.

pub mod blocks;
pub mod guide;
pub mod hook;
mod plan;
pub mod starter;
pub mod summary;

use anyhow::{Context, Result, bail};
use hook::Scope;
use plan::{State, Step};
use std::path::Path;

pub const FSCRIPTS: &str = "fscripts.md";

#[derive(Debug, Default, Clone)]
pub struct Opts {
    /// Also write GEMINI.md (an existing one is always updated).
    pub gemini: bool,
    /// Leave `.claude/settings.json` alone.
    pub no_hook: bool,
    /// `summary`: print the SessionStart hook JSON instead of text.
    pub hook: bool,
    /// Install without the confirmation of bare `fsr agents`.
    pub yes: bool,
    /// Only the hook, in the user's Claude Code settings (every project).
    pub global: bool,
}

fn width(steps: &[Step]) -> usize {
    steps.iter().map(|s| s.file.len()).max().unwrap_or(0)
}

fn has_problem(steps: &[Step]) -> bool {
    steps.iter().any(|s| s.state == State::Problem)
}

fn check_global(o: &Opts) -> Result<()> {
    if o.no_hook || o.gemini {
        bail!(
            "--global only manages the Claude Code hook in your user settings: leave out --no-hook and --gemini"
        );
    }
    Ok(())
}

fn install_plan(cwd: &Path, o: &Opts) -> Result<Vec<Step>> {
    if !o.global {
        return plan::install(cwd, o);
    }
    check_global(o)?;
    plan::global(true)
}

/// Exit code 1 when a file needs the user's attention (marked `!`).
pub fn install(cwd: &Path, o: &Opts) -> Result<i32> {
    let steps = install_plan(cwd, o)?;
    plan::apply(&steps)?;
    let w = width(&steps);
    for s in &steps {
        let mark = match (&s.state, s.changed()) {
            (State::Problem, _) => "!",
            (_, true) => "✓",
            _ => "·",
        };
        println!("  {mark} {:w$}  {:9}  {}", s.file, s.verb(), s.note);
    }
    if has_problem(&steps) {
        println!("\nThe files marked ! need a hand edit; then run `fsr agents install` again.");
        return Ok(1);
    }
    if o.global {
        println!(
            "\nNext: open claude in any folder with an fscripts.md: it shows the summary on open."
        );
    } else {
        println!(
            "\nNext: open claude, codex or grok in this folder and ask it to \"start the app\"."
        );
    }
    Ok(0)
}

pub fn uninstall(cwd: &Path, o: &Opts) -> Result<i32> {
    let steps = if o.global {
        check_global(o)?;
        plan::global(false)?
    } else {
        plan::uninstall(cwd, o)?
    };
    plan::apply(&steps)?;
    if !o.global {
        // Drop .claude/ if removing settings.json emptied it (fails when not empty).
        let _ = std::fs::remove_dir(cwd.join(".claude"));
    }
    let w = width(&steps);
    let shown: Vec<&Step> = steps
        .iter()
        .filter(|s| s.changed() || s.state == State::Problem)
        .collect();
    if shown.is_empty() {
        println!("Nothing to remove: fsr agents is not installed here.");
    }
    for s in &shown {
        match s.state {
            State::Problem => println!("  ! {:w$}  {}", s.file, s.note),
            _ => println!("  ✓ {:w$}  {}", s.file, s.verb()),
        }
    }
    if !o.global {
        println!("Kept the # Agent Guide section in fscripts.md: those rules are yours.");
    }
    Ok(i32::from(has_problem(&steps)))
}

/// True when `fsr agents install --global` is in effect.
fn global_hook_on() -> bool {
    hook::user_settings_path()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .and_then(|t| serde_json::from_str(&t).ok())
        .is_some_and(|v| hook::is_installed(&v, Scope::User))
}

/// Prints what `install` would change. Returns true when nothing would.
pub fn status(cwd: &Path, o: &Opts) -> Result<bool> {
    if !o.global && !cwd.join(FSCRIPTS).exists() {
        println!("  ✗ fscripts.md  not found: run `fsr generate` to create one");
        return Ok(false);
    }
    let steps = install_plan(cwd, o)?;
    let w = width(&steps);
    for s in &steps {
        let (mark, detail) = match (&s.state, s.file, s.changed()) {
            (State::Problem, ..) => ("✗", s.note.clone()),
            (State::Linked, ..) | (_, FSCRIPTS, false) => ("✓", s.note.clone()),
            (_, FSCRIPTS, true) => ("✗", "no # Agent Guide section".into()),
            (_, _, false) => ("✓", "up to date".into()),
            (_, _, true) if s.before.is_none() => ("✗", "missing".into()),
            _ => ("✗", "outdated".into()),
        };
        println!("  {mark} {:w$}  {detail}", s.file);
    }
    let ready = !has_problem(&steps) && steps.iter().all(|s| !s.changed());
    if o.global {
        println!(
            "\n{}",
            if ready {
                "Ready: Claude Code shows the fscripts.md summary in every project."
            } else {
                "Run `fsr agents install --global` to set it up."
            }
        );
        return Ok(ready);
    }
    if global_hook_on() {
        println!(
            "  · {}  global hook is on: Claude Code shows the summary in every project",
            plan::USER_SETTINGS
        );
    }
    if ready {
        println!("\nReady: claude, codex and grok read fscripts.md in this folder.");
    } else {
        println!("\nRun `fsr agents install` to set it up.");
    }
    Ok(ready)
}

/// `fsr agents summary`: the quick summary, or (`--hook`) the SessionStart
/// JSON, which stays silent when there is no fscripts.md.
pub fn summary(cwd: &Path, as_hook: bool) -> Result<i32> {
    let path = cwd.join(FSCRIPTS);
    let data = match std::fs::read_to_string(&path) {
        Ok(d) => d,
        Err(_) if as_hook => return Ok(0),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            bail!("No fscripts.md file found (run 'fsr generate')")
        }
        Err(e) => return Err(e).with_context(|| format!("reading {}", path.display())),
    };
    let body = crate::parse::strip_toc(&data);
    let text = summary::text(&crate::parse::parse(body), guide::find(body).as_ref());
    if as_hook {
        println!("{}", serde_json::to_string(&hook::output(&text))?);
    } else {
        println!("{text}");
    }
    Ok(0)
}

/// True when this folder's own Claude settings run fsr's project hook.
fn project_has_hook(cwd: &Path) -> bool {
    [hook::SETTINGS, ".claude/settings.local.json"]
        .iter()
        .any(|f| {
            std::fs::read_to_string(cwd.join(f))
                .ok()
                .and_then(|t| serde_json::from_str(&t).ok())
                .is_some_and(|v| hook::has_project_hook(&v))
        })
}

/// `fsr --agents-hook` / `fsr --agents-hook-global`: the SessionStart output.
/// The user hook stays quiet where the project's own hook shows the summary,
/// so it never appears twice.
pub fn hook_entry(cwd: &Path, scope: Scope) -> Result<i32> {
    if scope == Scope::User && project_has_hook(cwd) {
        return Ok(0);
    }
    summary(cwd, true)
}

/// A task named `agents` used to run as `fsr agents`; the built-in shadows it.
fn has_agents_task(cwd: &Path) -> bool {
    crate::parse::parse_script_file(cwd, None)
        .ok()
        .flatten()
        .is_some_and(|p| p.all_tasks.iter().any(|t| t.name == "agents"))
}

/// The set-up question of bare `fsr agents` (default No when a task named
/// `agents` exists, as that task then needs `fsr run agents`).
pub fn setup_confirm(global: bool, clash: bool) -> crate::ui::prompt::Confirm {
    let q = if global {
        "Add the fsr hook to your Claude Code user settings now?"
    } else {
        "Set up fscripts.md for AI coding agents now?"
    };
    let mut detail = Vec::new();
    if clash {
        detail.push("Your task named `agents` now runs with `fsr run agents`.".to_string());
    }
    let yes = if global {
        "fsr agents install --global"
    } else {
        "fsr agents install"
    };
    crate::ui::prompt::Confirm::new(q)
        .default(!clash)
        .detail(detail)
        .commands(Some(yes.into()), Some("fsr agents status".into()))
}

/// `fsr agents [install|uninstall|status|summary]`. Bare: the status, then
/// an offer to install (on a terminal, or right away with `--yes`).
pub fn cmd_agents(cwd: &Path, action: Option<&str>, o: &Opts, tty: bool) -> Result<i32> {
    match action {
        Some("install" | "init") => install(cwd, o),
        Some("uninstall" | "remove") => uninstall(cwd, o),
        Some("status") => status(cwd, o).map(|_| 0),
        Some("summary") => summary(cwd, o.hook),
        Some(other) => {
            bail!("Invalid action '{other}' (choices: install, uninstall, status, summary)")
        }
        None => {
            if status(cwd, o)? || (!o.global && !cwd.join(FSCRIPTS).exists()) {
                return Ok(0);
            }
            let clash = !o.global && has_agents_task(cwd);
            if clash {
                println!("Your task named `agents` now runs with `fsr run agents`.");
            }
            let ok = o.yes
                || (tty && {
                    use crate::ui::{nav, prompt};
                    let app = prompt::App::new("Agents")
                        .icon("🤖")
                        .tip("points AI coding agents at fscripts.md")
                        .back(nav::from_menu());
                    match prompt::confirm(&app, setup_confirm(o.global, clash))? {
                        Some(ok) => ok,
                        None => {
                            nav::unless_back(|| println!("Cancelled."));
                            return Ok(0);
                        }
                    }
                });
            if !ok {
                if tty {
                    println!("Cancelled.");
                }
                return Ok(0);
            }
            println!();
            install(cwd, o)
        }
    }
}

#[cfg(test)]
mod prompt_tests {
    use super::setup_confirm;

    #[test]
    fn setup_confirm_keeps_both_questions_and_the_clash_default() {
        let c = setup_confirm(false, false);
        assert_eq!(c.question, "Set up fscripts.md for AI coding agents now?");
        assert!(c.default && c.detail.is_empty());
        let c = setup_confirm(false, true);
        assert!(!c.default, "a task named agents defaults to No");
        assert!(c.detail[0].contains("fsr run agents"));
        let g = setup_confirm(true, false);
        assert_eq!(
            g.question,
            "Add the fsr hook to your Claude Code user settings now?"
        );
        assert_eq!(
            g.yes_command.as_deref(),
            Some("fsr agents install --global")
        );
    }
}
