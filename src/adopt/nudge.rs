//! The prompt bare `fsr` shows when package.json scripts aren't in fscripts.md.
//! Only on a terminal, never in CI, and each repo can say "never".

use super::{init, sync};
use crate::cache::Cache;
use crate::{parse, toc};
use anyhow::Result;
use serde_json::{Value, json};
use std::path::Path;

const SNOOZE_DAYS: i64 = 7;

/// What the nudge should offer, given the repo state and what was dismissed.
#[derive(Debug, PartialEq)]
pub enum Offer {
    None,
    /// No fscripts.md: convert this many scripts.
    Convert(usize),
    /// fscripts.md exists: add these new scripts.
    Add(Vec<String>),
}

fn key(cwd: &Path) -> String {
    format!("nudge:{}", cwd.display())
}

/// Decide the offer. `state` is the cached `{never, snoozeUntil, seen}`.
pub fn offer(cwd: &Path, state: &Value, now: i64) -> Offer {
    if state["never"].as_bool() == Some(true) {
        return Offer::None;
    }
    let Ok(scripts) = toc::package_scripts(cwd) else {
        return Offer::None;
    };
    let scripts = sync::importable(&scripts);
    if scripts.is_empty() {
        return Offer::None;
    }
    let Ok(md) = std::fs::read_to_string(cwd.join("fscripts.md")) else {
        let snoozed = state["snoozeUntil"].as_i64().is_some_and(|t| t > now);
        return if snoozed {
            Offer::None
        } else {
            Offer::Convert(scripts.len())
        };
    };
    let seen: Vec<&str> = state["seen"]
        .as_array()
        .map(|a| a.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default();
    let new: Vec<String> = sync::missing(&scripts, &parse::parse(parse::strip_toc(&md)))
        .into_iter()
        .map(|(k, _)| k)
        .filter(|k| !seen.contains(&k.as_str()))
        .collect();
    if new.is_empty() {
        Offer::None
    } else {
        Offer::Add(new)
    }
}

fn disabled() -> bool {
    ["CI", "FSR_NO_NUDGE"]
        .iter()
        .any(|v| std::env::var(v).is_ok_and(|s| !s.is_empty() && s != "0" && s != "false"))
}

/// Run the nudge for bare `fsr` on a terminal. Errors never block the menu.
pub fn maybe_nudge(cwd: &Path, cache: &Cache) {
    if disabled() {
        return;
    }
    if let Err(e) = nudge(cwd, cache) {
        eprintln!("\x1b[2m[fsr] skipped the package.json check: {e:#}\x1b[22m");
    }
}

fn nudge(cwd: &Path, cache: &Cache) -> Result<()> {
    let k = key(cwd);
    let state = cache
        .get(&k)?
        .map(|e| e["value"].clone())
        .unwrap_or(json!({}));
    let now = chrono::Local::now().timestamp();
    let (prompt, names) = match offer(cwd, &state, now) {
        Offer::None => return Ok(()),
        Offer::Convert(n) => (
            format!(
                "This repo has {n} package.json script(s) and no fscripts.md. Turn them into a documented fscripts.md?"
            ),
            Vec::new(),
        ),
        Offer::Add(names) => (
            format!(
                "{} package.json script(s) aren't in fscripts.md: {}. Add them?",
                names.len(),
                names.join(", ")
            ),
            names,
        ),
    };
    let choice = dialoguer::Select::new()
        .with_prompt(prompt)
        .items(["Yes", "Not now", "Never for this repo"])
        .default(0)
        .interact_opt()?;
    match choice {
        Some(0) if names.is_empty() => {
            init::cmd_init(cwd, &init::InitOpts::default(), true)?;
        }
        Some(0) => {
            let offered: Vec<(String, String)> = toc::package_scripts(cwd)?
                .into_iter()
                .filter(|(k, _)| names.contains(k))
                .collect();
            init::convert(cwd, &offered, true)?;
            eprintln!("\x1b[32m✔\x1b[39m added {}", names.join(", "));
        }
        Some(2) => {
            cache.set(&k, json!({"never": true}), false)?;
        }
        _ if names.is_empty() => {
            let until = now + SNOOZE_DAYS * 86_400;
            cache.set(&k, json!({"snoozeUntil": until}), false)?;
        }
        _ => {
            let mut seen: Vec<Value> = state["seen"].as_array().cloned().unwrap_or_default();
            seen.extend(names.into_iter().map(Value::String));
            cache.set(&k, json!({"seen": seen}), false)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn repo(md: Option<&str>) -> tempfile::TempDir {
        let d = tempfile::tempdir().unwrap();
        std::fs::write(
            d.path().join("package.json"),
            r#"{"scripts":{"dev":"next dev","lint":"eslint ."}}"#,
        )
        .unwrap();
        if let Some(m) = md {
            std::fs::write(d.path().join("fscripts.md"), m).unwrap();
        }
        d
    }
    #[test]
    fn offers_convert_until_snoozed_or_never() {
        let d = repo(None);
        assert_eq!(offer(d.path(), &json!({}), 100), Offer::Convert(2));
        assert_eq!(
            offer(d.path(), &json!({"snoozeUntil": 200}), 100),
            Offer::None
        );
        assert_eq!(
            offer(d.path(), &json!({"snoozeUntil": 50}), 100),
            Offer::Convert(2)
        );
        assert_eq!(offer(d.path(), &json!({"never": true}), 100), Offer::None);
    }
    #[test]
    fn offers_only_unseen_missing_scripts() {
        let d = repo(Some("# A\n\n## dev\n\n```bash\nnext dev\n```\n"));
        assert_eq!(
            offer(d.path(), &json!({}), 0),
            Offer::Add(vec!["lint".into()])
        );
        assert_eq!(offer(d.path(), &json!({"seen": ["lint"]}), 0), Offer::None);
    }
    #[test]
    fn no_package_json_no_offer() {
        let d = tempfile::tempdir().unwrap();
        assert_eq!(offer(d.path(), &json!({}), 0), Offer::None);
    }
}
