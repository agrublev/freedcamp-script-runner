//! Ports of `lib/release/bump.js`, `lib/upgradePackages.js`, `lib/git/validateNotDev.js`
//! and a reduced `lib/git/commit.js`. All external commands run without a shell
//! (argument arrays) and any failure is a non-zero exit.

use crate::fsutil;
use crate::ui::nav;
use crate::ui::prompt::{self, App, Choice, Confirm, Text};
use anyhow::{Context, Result, bail};
use std::path::Path;
use std::process::Command;

pub fn run(cmd: &str, args: &[&str], cwd: &Path) -> Result<()> {
    let st = Command::new(cmd)
        .args(args)
        .current_dir(cwd)
        .status()
        .with_context(|| format!("spawning {cmd}"))?;
    if !st.success() {
        bail!(
            "{cmd} {} exited with code {}",
            args.join(" "),
            crate::runner::exit_code(st)
        );
    }
    Ok(())
}

pub(crate) fn capture(cmd: &str, args: &[&str], cwd: &Path) -> Result<String> {
    let o = Command::new(cmd)
        .args(args)
        .current_dir(cwd)
        .output()
        .with_context(|| format!("spawning {cmd}"))?;
    if !o.status.success() {
        bail!(
            "{cmd} {} failed: {}",
            args.join(" "),
            String::from_utf8_lossy(&o.stderr).trim()
        );
    }
    Ok(String::from_utf8_lossy(&o.stdout).trim().to_string())
}

pub fn current_branch(cwd: &Path) -> Result<String> {
    capture("git", &["rev-parse", "--abbrev-ref", "HEAD"], cwd)
}

/// `fsr branch`: refuse to work on Development; offer to create a feature branch.
pub fn cmd_branch(cwd: &Path) -> Result<()> {
    if current_branch(cwd)? != "Development" {
        return Ok(());
    }
    if !prompt::is_interactive() {
        eprintln!("\x1b[1;4;31mDO NO MAKE CHANGES IN DEV!\x1b[0m");
    }
    let app = App::new("Branch")
        .icon("🌿")
        .tip("work on a feature branch, never on Development")
        .status("on Development")
        .no_tty("Create the branch with `git checkout -b <name>`.");
    let Some(name) = prompt::text(&app, branch_text())? else {
        println!("Cancelled — no branch created.");
        return Ok(());
    };
    if name != "Development" && name != "cancel" && !name.trim().is_empty() {
        run("git", &["checkout", "-b", name.trim()], cwd)?;
        eprintln!("New branch {} created", name.trim());
    }
    Ok(())
}

/// The `Name new feature branch` question.
pub fn branch_text() -> Text {
    Text::new("Name new feature branch")
        .placeholder("feat/my-change")
        .warn("DO NO MAKE CHANGES IN DEV!")
        .help("Creates the branch with git checkout -b <name>.")
        .help("Type cancel (or press Esc) to stay on Development.")
        .command("git checkout -b {}")
}

/// The bump kinds, in menu order.
pub const BUMP_KINDS: [&str; 3] = ["patch", "minor", "major"];

/// `current` bumped by `kind` (`1.2.3` → patch `1.2.4`, minor `1.3.0`,
/// major `2.0.0`); `None` when `current` is not a plain `x.y.z`.
pub fn next_version(current: &str, kind: &str) -> Option<String> {
    let mut parts = current.trim().trim_start_matches('v').split('.');
    let mut n = || parts.next()?.parse::<u64>().ok();
    let (ma, mi, pa) = (n()?, n()?, n()?);
    if parts.next().is_some() {
        return None;
    }
    match kind {
        "patch" => Some(format!("{ma}.{mi}.{}", pa + 1)),
        "minor" => Some(format!("{ma}.{}.0", mi + 1)),
        "major" => Some(format!("{}.0.0", ma + 1)),
        _ => None,
    }
}

/// The `How big of a bump is this?` choices; summaries preview
/// `current → next` when `current` parses.
pub fn bump_choices(current: Option<&str>) -> Vec<Choice> {
    let plain = [
        (
            "🩹",
            "Bug fixes only",
            "Bumps the last number: fixes that change no behaviour users rely on.",
        ),
        (
            "✨",
            "New features, nothing breaks",
            "Bumps the middle number and resets the last: new, backwards-compatible features.",
        ),
        (
            "💥",
            "Breaking changes",
            "Bumps the first number and resets the others: changes that can break users.",
        ),
    ];
    BUMP_KINDS
        .iter()
        .zip(plain)
        .zip(['p', 'm', 'M'])
        .map(|((kind, (icon, text, detail)), key)| {
            let summary = match current.and_then(|c| next_version(c, kind).map(|n| (c, n))) {
                Some((c, n)) => format!("{} → {n}  {text}", c.trim()),
                None => text.to_string(),
            };
            Choice::new(*kind)
                .icon(icon)
                .summary(summary)
                .detail(detail)
                .hotkey(key)
                .command(format!("fsr bump --type {kind}"))
        })
        .collect()
}

fn bump_app(version: &str) -> App {
    let status = if version.is_empty() {
        String::new()
    } else {
        format!("v{version}")
    };
    App::new("Bump")
        .icon("📦")
        .tip("sets the new version in package.json (and Cargo.toml)")
        .status(status)
}

/// Set `[package] version` in Cargo.toml (and the package's Cargo.lock entry)
/// to match package.json. Returns false when there is no Cargo.toml.
pub fn sync_cargo_version(cwd: &Path, version: &str) -> Result<bool> {
    let toml_path = cwd.join("Cargo.toml");
    let Ok(toml) = std::fs::read_to_string(&toml_path) else {
        return Ok(false);
    };
    let (mut in_pkg, mut name, mut done) = (false, None::<String>, false);
    let mut out = String::with_capacity(toml.len());
    for line in toml.split_inclusive('\n') {
        let t = line.trim();
        if t.starts_with('[') {
            in_pkg = t == "[package]";
        } else if in_pkg {
            if let Some(v) = t
                .strip_prefix("name")
                .map(str::trim_start)
                .and_then(|r| r.strip_prefix('='))
            {
                name = Some(v.trim().trim_matches('"').to_string());
            } else if !done && t.starts_with("version") && t[7..].trim_start().starts_with('=') {
                let nl = if line.ends_with('\n') { "\n" } else { "" };
                out.push_str(&format!("version = \"{version}\"{nl}"));
                done = true;
                continue;
            }
        }
        out.push_str(line);
    }
    if !done {
        return Ok(false);
    }
    fsutil::write_atomic(&toml_path, out.as_bytes())?;
    let lock_path = cwd.join("Cargo.lock");
    if let (Some(name), Ok(lock)) = (name, std::fs::read_to_string(&lock_path)) {
        let needle = format!("name = \"{name}\"\nversion = \"");
        if let Some(i) = lock.find(&needle) {
            let start = i + needle.len();
            if let Some(end) = lock[start..].find('"') {
                let new = format!("{}{version}{}", &lock[..start], &lock[start + end..]);
                fsutil::write_atomic(&lock_path, new.as_bytes())?;
            }
        }
    }
    Ok(true)
}

/// `fsr bump [type] [--skip-git]` (bump.js).
pub fn cmd_bump(cwd: &Path, kind: Option<String>, skip_git: bool) -> Result<()> {
    let pkg = cwd.join("package.json");
    if !pkg.exists() {
        bail!("Cannot find package.json file in the current directory");
    }
    let current = fsutil::read_json(&pkg)
        .ok()
        .and_then(|v| v["version"].as_str().map(String::from))
        .unwrap_or_default();
    // Nothing has run before these two questions: Esc goes back to the menu.
    let app = bump_app(&current).back(nav::from_menu());
    let kind = match kind {
        Some(k) if BUMP_KINDS.contains(&k.as_str()) => k,
        Some(k) => bail!("unknown bump type {k}"),
        None => {
            let app = app
                .clone()
                .no_tty("Pass the bump type: `fsr bump --type patch|minor|major`.");
            let q = "How big of a bump is this?";
            match prompt::select(&app, q, bump_choices(Some(&current)), 0)? {
                Some(i) => BUMP_KINDS[i].to_string(),
                None => {
                    nav::unless_back(|| println!("Bump cancelled."));
                    return Ok(());
                }
            }
        }
    };
    let tag = if skip_git {
        false
    } else {
        let c = Confirm::new("Add git tag?")
            .default(false)
            .detail([
                format!("Yes commits the {kind} bump, tags it and pushes the tags to origin."),
                "No only changes the version files.".to_string(),
            ])
            .commands(
                Some(format!("fsr bump --type {kind}")),
                Some(format!("fsr bump --type {kind} --skip-git")),
            );
        let app = app.no_tty("Pass --skip-git to bump without a tag prompt.");
        match prompt::confirm(&app, c)? {
            Some(t) => t,
            None => {
                nav::unless_back(|| println!("Bump cancelled."));
                return Ok(());
            }
        }
    };
    run(
        "yarn",
        &[
            "version",
            &format!("--{kind}"),
            "--no-git-tag-version",
            "--no-commit-hooks",
        ],
        cwd,
    )?;
    let version = fsutil::read_json(&pkg)?["version"]
        .as_str()
        .unwrap_or("")
        .to_string();
    if sync_cargo_version(cwd, &version)? {
        println!("Cargo.toml version -> {version}");
    }
    if tag {
        // `yarn version` already ran: Esc skips (empty description).
        let t = Text::new("Describe what was changed")
            .allow_empty(true)
            .help("Optional: added under VERSION x.y.z in the tag commit message.")
            .help("Leave it empty or press Esc to skip it.")
            .esc_skip();
        let Some(desc) = prompt::text(&bump_app(&version), t)? else {
            // Ctrl+C: stop before anything is committed.
            println!("Tag cancelled — the version files changed but nothing was committed.");
            println!("\nNew version: {version}\n");
            return Ok(());
        };
        let mut msg = format!("VERSION {version}");
        if !desc.trim().is_empty() {
            msg.push_str(&format!("\n\n{}", desc.trim()));
        }
        run("git", &["add", "."], cwd)?;
        run("git", &["commit", "-m", &msg], cwd)?;
        run(
            "git",
            &[
                "tag",
                "-a",
                &format!("v{version}"),
                "-m",
                &format!("VERSION {version}"),
            ],
            cwd,
        )?;
        run("git", &["push", "origin", "--tags"], cwd)?;
    }
    println!("\nNew version: {version}\n");
    Ok(())
}

/// Packages to upgrade per section, honouring `fscripts["ignore-upgrade"]`.
pub fn upgrade_plan(pkg: &serde_json::Value) -> Vec<(&'static str, Vec<String>)> {
    let ignore: Vec<&str> = pkg["fscripts"]["ignore-upgrade"]
        .as_array()
        .map(|a| a.iter().filter_map(|v| v.as_str()).collect())
        .unwrap_or_default();
    ["dependencies", "devDependencies", "peerDependencies"]
        .into_iter()
        .filter_map(|s| {
            pkg[s].as_object().map(|m| {
                (
                    s,
                    m.keys()
                        .filter(|k| !ignore.contains(&k.as_str()))
                        .cloned()
                        .collect::<Vec<_>>(),
                )
            })
        })
        .filter(|(_, v)| !v.is_empty())
        .collect()
}

/// `fsr upgrade` (upgradePackages.js): `yarn add <pkg>@latest …` per section.
/// Unlike JS, a failing yarn call makes fsr exit non-zero (after trying all sections).
pub fn cmd_upgrade(cwd: &Path) -> Result<()> {
    let path = cwd.join("package.json");
    if !path.exists() {
        bail!("Cannot find package.json file in the current directory");
    }
    let before = fsutil::read_json(&path)?;
    let mut failed = false;
    for (section, pkgs) in upgrade_plan(&before) {
        let mut args = vec!["add".to_string()];
        if section == "devDependencies" {
            args.push("--dev".into()); // JS omitted this and moved devDeps into dependencies
        } else if section == "peerDependencies" {
            args.push("--peer".into());
        }
        args.extend(pkgs.iter().map(|p| format!("{p}@latest")));
        let refs: Vec<&str> = args.iter().map(String::as_str).collect();
        if let Err(e) = run("yarn", &refs, cwd) {
            eprintln!("\x1b[31m[Error]:\x1b[0m {e:#}");
            failed = true;
            continue;
        }
        let after = fsutil::read_json(&path)?;
        for p in &pkgs {
            if before[section][p] != after[section][p] {
                println!(
                    "\x1b[32m[Done]:\x1b[0m Updated: {p} from: {} | to: {}",
                    before[section][p], after[section][p]
                );
            }
        }
    }
    if failed {
        bail!("some upgrades failed");
    }
    Ok(())
}

/// `fsr commit` — see [`crate::ai_commit`] (port of `lib/git/commit.js`).
pub fn cmd_commit(cwd: &Path, yes: bool) -> Result<()> {
    crate::ai_commit::cmd_commit(cwd, yes)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn next_version_bumps_each_part() {
        assert_eq!(next_version("1.2.3", "patch").as_deref(), Some("1.2.4"));
        assert_eq!(next_version("1.2.3", "minor").as_deref(), Some("1.3.0"));
        assert_eq!(next_version("1.2.3", "major").as_deref(), Some("2.0.0"));
        assert_eq!(
            next_version(" v7.7.12 ", "patch").as_deref(),
            Some("7.7.13")
        );
        for bad in ["", "1.2", "1.2.3.4", "1.2.3-beta.1", "x.y.z"] {
            assert_eq!(next_version(bad, "patch"), None, "{bad}");
        }
        assert_eq!(next_version("1.2.3", "huge"), None);
    }
    #[test]
    fn bump_choices_preview_the_next_version() {
        let c = bump_choices(Some("1.2.3"));
        let labels: Vec<_> = c.iter().map(|c| c.label.as_str()).collect();
        assert_eq!(labels, BUMP_KINDS);
        assert!(
            c[0].summary.starts_with("1.2.3 → 1.2.4"),
            "{}",
            c[0].summary
        );
        assert!(c[1].summary.starts_with("1.2.3 → 1.3.0"));
        assert!(c[2].summary.starts_with("1.2.3 → 2.0.0"));
        assert_eq!(c[1].command.as_deref(), Some("fsr bump --type minor"));
        let keys: Vec<_> = c.iter().map(|c| c.hotkey).collect();
        assert_eq!(keys, [Some('p'), Some('m'), Some('M')]);
    }
    #[test]
    fn bump_choices_fall_back_to_plain_text() {
        for cur in [None, Some(""), Some("1.0.0-rc.1")] {
            let c = bump_choices(cur);
            assert_eq!(c[0].summary, "Bug fixes only", "{cur:?}");
            assert!(!c[2].summary.contains('→'));
        }
    }
    #[test]
    fn branch_text_warns_and_rejects_empty() {
        let t = branch_text();
        assert_eq!(t.question, "Name new feature branch");
        assert_eq!(t.warn, ["DO NO MAKE CHANGES IN DEV!"]);
        assert!(!t.allow_empty && !t.esc_skip);
        assert!(t.help.iter().any(|h| h.contains("cancel")));
    }
    #[test]
    fn sync_cargo_version_updates_toml_and_lock() {
        let d = tempfile::tempdir().unwrap();
        std::fs::write(
            d.path().join("Cargo.toml"),
            "[package]\nname = \"fsr\"\nversion = \"1.0.0\"\n\n[dependencies]\nfoo = { version = \"2\" }\n",
        )
        .unwrap();
        std::fs::write(
            d.path().join("Cargo.lock"),
            "[[package]]\nname = \"foo\"\nversion = \"2.0.0\"\n\n[[package]]\nname = \"fsr\"\nversion = \"1.0.0\"\n",
        )
        .unwrap();
        assert!(sync_cargo_version(d.path(), "1.2.3").unwrap());
        let t = std::fs::read_to_string(d.path().join("Cargo.toml")).unwrap();
        assert!(t.contains("version = \"1.2.3\"") && t.contains("foo = { version = \"2\" }"));
        let l = std::fs::read_to_string(d.path().join("Cargo.lock")).unwrap();
        assert!(l.contains("name = \"fsr\"\nversion = \"1.2.3\"") && l.contains("2.0.0"));
        assert!(!sync_cargo_version(tempfile::tempdir().unwrap().path(), "1.0.0").unwrap());
    }

    #[test]
    fn upgrade_plan_respects_ignore() {
        let pkg = serde_json::json!({"dependencies": {"a": "1", "b": "1"}, "devDependencies": {"c": "1"}, "fscripts": {"ignore-upgrade": ["b", "c"]}});
        assert_eq!(
            upgrade_plan(&pkg),
            vec![("dependencies", vec!["a".to_string()])]
        );
    }
    #[test]
    fn branch_detection_and_run_errors() {
        let d = tempfile::tempdir().unwrap();
        if Command::new("git").arg("--version").output().is_err() {
            return;
        }
        run("git", &["init", "-q", "-b", "feature/x"], d.path()).unwrap();
        run(
            "git",
            &[
                "-c",
                "user.email=a@b",
                "-c",
                "user.name=a",
                "commit",
                "-q",
                "--allow-empty",
                "-m",
                "x",
            ],
            d.path(),
        )
        .unwrap();
        assert_eq!(current_branch(d.path()).unwrap(), "feature/x");
        cmd_branch(d.path()).unwrap(); // not Development → no prompt
        assert!(run("git", &["nope-subcommand"], d.path()).is_err());
    }
}
