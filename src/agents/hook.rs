//! The Claude Code SessionStart hook: on a new session (and after `/clear`) it
//! shows the user a quick summary of fscripts.md and tells Claude it was shown.
//! A project's `.claude/settings.json` runs `fsr --agents-hook`; the user's
//! settings (`fsr agents install --global`) run `fsr --agents-hook-global`,
//! which stays quiet where a project hook already shows the summary.
//!
//! Grok Build also reads `.claude/settings.json`, but its SessionStart sources
//! are `new`/`load`, so `startup|clear` never fires there: Grok shows hook
//! messages only after the first prompt and doesn't pass them to its model,
//! which would just duplicate the summary its model gives (see AGENTS.md).

use anyhow::{Result, bail};
use serde_json::{Value, json};
use std::path::PathBuf;

pub const SETTINGS: &str = ".claude/settings.json";
/// Hidden flags, not `fsr agents …`: releases before `fsr agents` would run a
/// task named `agents`, but they reject an unknown flag (exit 2, no stdout).
/// `exit 0` keeps Claude Code from reporting an error when fsr is missing or
/// old. Claude runs these with bash, or with PowerShell on Windows without
/// Git Bash; `;` and `exit` work in both.
pub const COMMAND: &str = "fsr --agents-hook; exit 0";
pub const USER_COMMAND: &str = "fsr --agents-hook-global; exit 0";
const USER_FLAG: &str = "--agents-hook-global";
/// Commands fsr installed (current and earlier), so installs refresh them.
const MARKS: &[&str] = &["fsr --agents-hook", "fsr agents summary --hook"];
const MATCHER: &str = "startup|clear";
const TIMEOUT_SECS: u64 = 10;
/// Claude Code caps hook context at 10,000 characters.
const MAX_CHARS: usize = 4_000;

/// Which settings file the hook lives in.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Scope {
    /// `.claude/settings.json` in one project, shared through git.
    Project,
    /// The user's Claude Code settings: every project with an fscripts.md.
    User,
}

impl Scope {
    pub fn entry(self) -> Value {
        let command = match self {
            Scope::Project => COMMAND,
            Scope::User => USER_COMMAND,
        };
        json!({
            "matcher": MATCHER,
            "hooks": [{"type": "command", "command": command, "timeout": TIMEOUT_SECS}]
        })
    }
}

/// Claude Code's user settings: `$CLAUDE_CONFIG_DIR/settings.json`, else
/// `~/.claude/settings.json`.
pub fn user_settings_path() -> Option<PathBuf> {
    let var = |k: &str| std::env::var_os(k).filter(|v| !v.is_empty());
    let dir = var("CLAUDE_CONFIG_DIR").map(PathBuf::from).or_else(|| {
        var("HOME")
            .or_else(|| var("USERPROFILE"))
            .map(|h| PathBuf::from(h).join(".claude"))
    })?;
    Some(dir.join("settings.json"))
}

/// One hook handler that fsr installed.
fn is_ours(handler: &Value) -> bool {
    handler["command"]
        .as_str()
        .is_some_and(|c| MARKS.iter().any(|m| c.contains(m)))
}

fn has_ours(group: &Value) -> bool {
    group["hooks"]
        .as_array()
        .is_some_and(|hs| hs.iter().any(is_ours))
}

/// `group` without fsr's handlers; `None` when that leaves it empty.
fn strip_ours(mut group: Value) -> Option<Value> {
    if let Some(hs) = group["hooks"].as_array_mut() {
        hs.retain(|h| !is_ours(h));
    }
    group["hooks"]
        .as_array()
        .is_some_and(|hs| !hs.is_empty())
        .then_some(group)
}

fn session_start(settings: &Value) -> &[Value] {
    settings["hooks"]["SessionStart"]
        .as_array()
        .map_or(&[], Vec::as_slice)
}

fn handlers(settings: &Value) -> impl Iterator<Item = &Value> {
    session_start(settings)
        .iter()
        .filter_map(|g| g["hooks"].as_array())
        .flatten()
}

/// True when `scope`'s current entry is installed exactly once.
pub fn is_installed(settings: &Value, scope: Scope) -> bool {
    handlers(settings).filter(|h| is_ours(h)).count() == 1
        && session_start(settings).contains(&scope.entry())
}

/// True when a project hook (not the user one) is in these settings.
pub fn has_project_hook(settings: &Value) -> bool {
    handlers(settings)
        .any(|h| is_ours(h) && !h["command"].as_str().is_some_and(|c| c.contains(USER_FLAG)))
}

/// `settings` with exactly one current fsr entry, where the first old one
/// was. Only fsr's handlers are touched: the user's hooks, even in the same
/// matcher group, stay.
pub fn with_hook(mut settings: Value, scope: Scope) -> Result<Value> {
    if is_installed(&settings, scope) {
        return Ok(settings);
    }
    let Some(root) = settings.as_object_mut() else {
        bail!("the settings file is not a JSON object");
    };
    let hooks = root.entry("hooks").or_insert_with(|| json!({}));
    let Some(hooks) = hooks.as_object_mut() else {
        bail!("\"hooks\" in the settings file is not an object");
    };
    let list = hooks.entry("SessionStart").or_insert_with(|| json!([]));
    let Some(list) = list.as_array_mut() else {
        bail!("\"hooks.SessionStart\" in the settings file is not an array");
    };
    let mut out = Vec::with_capacity(list.len() + 1);
    let mut placed = false;
    for g in std::mem::take(list) {
        if !has_ours(&g) {
            out.push(g);
            continue;
        }
        out.extend(strip_ours(g));
        if !placed {
            out.push(scope.entry());
            placed = true;
        }
    }
    if !placed {
        out.push(scope.entry());
    }
    *list = out;
    Ok(settings)
}

/// `settings` without fsr's handlers; groups and containers that this leaves
/// empty are dropped.
pub fn without_hook(mut settings: Value) -> Value {
    let Some(hooks) = settings.get_mut("hooks").and_then(Value::as_object_mut) else {
        return settings;
    };
    if let Some(list) = hooks.get_mut("SessionStart").and_then(Value::as_array_mut) {
        *list = std::mem::take(list)
            .into_iter()
            .filter_map(|g| if has_ours(&g) { strip_ours(g) } else { Some(g) })
            .collect();
        if list.is_empty() {
            hooks.remove("SessionStart");
        }
    }
    if hooks.is_empty()
        && let Some(root) = settings.as_object_mut()
    {
        root.remove("hooks");
    }
    settings
}

fn cap(s: &str) -> String {
    if s.chars().count() <= MAX_CHARS {
        return s.to_string();
    }
    let cut: String = s.chars().take(MAX_CHARS - 1).collect();
    format!("{cut}…")
}

/// What the hook prints: the summary for the user, and for the model a note
/// not to repeat it plus where the rules are (enough on its own when only the
/// user hook is installed and the project has no AGENTS.md or CLAUDE.md).
pub fn output(summary: &str) -> Value {
    let s = cap(summary);
    json!({
        "systemMessage": s,
        "hookSpecificOutput": {
            "hookEventName": "SessionStart",
            "additionalContext": format!(
                "fsr's SessionStart hook already showed the user this summary of fscripts.md, so don't repeat it in your first reply. This project's tasks and workflow rules are in fscripts.md: read it before you start the app, run tests or builds, commit, branch, open a pull request, release or deploy, follow its `# Agent Guide` section, and run tasks with `fsr run <name>` from the folder that holds it.\n\n{s}"
            )
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use Scope::{Project, User};

    #[test]
    fn adds_once_and_keeps_other_settings() {
        let user = json!({
            "permissions": {"allow": ["Bash(ls)"]},
            "hooks": {
                "SessionStart": [{"hooks": [{"type": "command", "command": "echo hi"}]}],
                "Stop": [{"hooks": [{"type": "command", "command": "say done"}]}]
            }
        });
        let once = with_hook(user.clone(), Project).unwrap();
        assert!(is_installed(&once, Project) && !is_installed(&once, User));
        assert_eq!(once["permissions"], user["permissions"]);
        assert_eq!(once["hooks"]["Stop"], user["hooks"]["Stop"]);
        assert_eq!(
            once["hooks"]["SessionStart"][0],
            user["hooks"]["SessionStart"][0]
        );
        assert_eq!(
            with_hook(once.clone(), Project).unwrap(),
            once,
            "idempotent"
        );
        let fresh = with_hook(json!({}), Project).unwrap();
        assert_eq!(fresh, json!({"hooks": {"SessionStart": [Project.entry()]}}));
    }

    #[test]
    fn refreshes_outdated_and_duplicate_entries() {
        let old = json!({"matcher": "startup", "hooks": [{"type": "command", "command": "fsr agents summary --hook 2>/dev/null || true"}]});
        let s = json!({"hooks": {"SessionStart": [{"hooks": []}, old.clone(), old]}});
        assert!(!is_installed(&s, Project));
        let fixed = with_hook(s, Project).unwrap();
        assert_eq!(
            fixed["hooks"]["SessionStart"],
            json!([{"hooks": []}, Project.entry()])
        );
    }

    #[test]
    fn keeps_user_hooks_that_share_the_group() {
        let mine = json!({"type": "command", "command": "./mine.sh"});
        let old = json!({"type": "command", "command": "fsr agents summary --hook; exit 0"});
        let s = json!({"hooks": {"SessionStart": [{"matcher": "startup", "hooks": [mine.clone(), old]}]}});
        let fixed = with_hook(s, Project).unwrap();
        let kept = json!({"matcher": "startup", "hooks": [mine]});
        assert_eq!(
            fixed["hooks"]["SessionStart"],
            json!([kept, Project.entry()])
        );
        assert!(is_installed(&fixed, Project));
        assert_eq!(
            with_hook(fixed.clone(), Project).unwrap(),
            fixed,
            "idempotent"
        );
        assert_eq!(
            without_hook(fixed),
            json!({"hooks": {"SessionStart": [kept]}})
        );
    }

    #[test]
    fn user_scope_has_its_own_command() {
        let global = with_hook(json!({"model": "x"}), User).unwrap();
        assert!(is_installed(&global, User) && !is_installed(&global, Project));
        assert_eq!(
            global["hooks"]["SessionStart"][0]["hooks"][0]["command"],
            USER_COMMAND
        );
        assert!(
            !has_project_hook(&global),
            "the user hook isn't a project hook"
        );
        assert!(has_project_hook(&with_hook(json!({}), Project).unwrap()));
        let legacy = json!({"hooks": {"SessionStart": [{"hooks": [{"command": "fsr agents summary --hook"}]}]}});
        assert!(has_project_hook(&legacy));
        assert_eq!(without_hook(global), json!({"model": "x"}));
    }

    #[test]
    fn removal_drops_only_ours() {
        let user = json!({"hooks": {"SessionStart": [{"hooks": [{"type": "command", "command": "echo hi"}]}]}});
        let both = with_hook(user.clone(), Project).unwrap();
        assert_eq!(without_hook(both), user);
        let only = with_hook(json!({"model": "x"}), Project).unwrap();
        assert_eq!(without_hook(only), json!({"model": "x"}));
        assert_eq!(without_hook(json!({"a": 1})), json!({"a": 1}));
    }

    #[test]
    fn rejects_unexpected_shapes() {
        assert!(with_hook(json!([]), Project).is_err());
        assert!(with_hook(json!({"hooks": []}), Project).is_err());
        assert!(with_hook(json!({"hooks": {"SessionStart": {}}}), Project).is_err());
    }

    #[test]
    fn output_shows_summary_and_tells_the_model() {
        let o = output("line 1\nline 2");
        assert_eq!(o["systemMessage"], "line 1\nline 2");
        assert_eq!(o["hookSpecificOutput"]["hookEventName"], "SessionStart");
        let ctx = o["hookSpecificOutput"]["additionalContext"]
            .as_str()
            .unwrap();
        assert!(ctx.contains("don't repeat it") && ctx.contains("fsr run <name>"));
        assert!(ctx.ends_with("line 1\nline 2"));
        let big = output(&"x".repeat(MAX_CHARS * 2));
        assert_eq!(
            big["systemMessage"].as_str().unwrap().chars().count(),
            MAX_CHARS
        );
    }
}
