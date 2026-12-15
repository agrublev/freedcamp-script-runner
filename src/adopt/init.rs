//! `fsr init` and `fsr sync`: turn package.json scripts into fscripts.md.

use super::pkg::{self, ShimReport};
use super::sync;
use crate::{fsutil, parse, toc};
use anyhow::Result;
use std::path::Path;

/// `fsr init` options. Interactive runs ask for what isn't set.
#[derive(Debug, Default, Clone)]
pub struct InitOpts {
    pub yes: bool,
    pub shims: bool,
    pub no_footer: bool,
    pub badge: bool,
    pub dev_dep: bool,
}

const FSCRIPTS: &str = "fscripts.md";

/// A yes/no question of `fsr init`: Esc answers No; q / Ctrl+C / a signal
/// return the [`prompt::Quit`](crate::ui::prompt::Quit) error, which stops
/// `fsr init` before its next question.
fn ask(question: &str, default: bool) -> Result<bool> {
    use crate::ui::prompt;
    let app = prompt::App::new("Init")
        .icon("🌱")
        .tip("turns package.json scripts into fscripts.md")
        .no_tty("Pass --yes, or the flag for this option.");
    Ok(prompt::confirm(&app, ask_confirm(question, default))?.unwrap_or(false))
}

/// The spec of an [`ask`] question.
pub fn ask_confirm(question: &str, default: bool) -> crate::ui::prompt::Confirm {
    crate::ui::prompt::Confirm::new(question)
        .default(default)
        .esc_no()
}

fn log(m: &str) {
    eprintln!("{m}");
}

/// Write fscripts.md (new) or add the missing scripts (existing). Returns added names.
pub fn convert(cwd: &Path, scripts: &[(String, String)], footer: bool) -> Result<Vec<String>> {
    let path = cwd.join(FSCRIPTS);
    let plain = sync::importable(scripts);
    if !path.exists() {
        if plain.is_empty() {
            return Ok(Vec::new());
        }
        let mut md = toc::generate_fscripts(&plain);
        if footer {
            md = format!("{}\n\n{}", md.trim_end(), sync::footer());
        }
        fsutil::write_atomic(&path, md.as_bytes())?;
        return Ok(plain.into_iter().map(|(k, _)| k).collect());
    }
    let md = std::fs::read_to_string(&path)?;
    let items = sync::missing(&plain, &parse::parse(parse::strip_toc(&md)));
    if !items.is_empty() {
        fsutil::write_atomic(&path, sync::append_tasks(&md, &items).as_bytes())?;
    }
    Ok(items.into_iter().map(|(k, _)| k).collect())
}

fn report_shims(r: &ShimReport) {
    if !r.shimmed.is_empty() {
        log(&format!(
            "\x1b[32m✔\x1b[39m package.json now runs through fsr: {}",
            r.shimmed.join(", ")
        ));
    }
    for (name, why) in &r.skipped {
        log(&format!("  \x1b[2mkept {name} ({why})\x1b[22m"));
    }
}

/// Task bodies from fscripts.md, for the shim loop check.
fn task_bodies(cwd: &Path) -> Vec<(String, String)> {
    std::fs::read_to_string(cwd.join(FSCRIPTS))
        .map(|md| {
            parse::parse(parse::strip_toc(&md))
                .all_tasks
                .into_iter()
                .map(|t| (t.name, t.script))
                .collect()
        })
        .unwrap_or_default()
}

/// `fsr init`.
pub fn cmd_init(cwd: &Path, o: &InitOpts, tty: bool) -> Result<i32> {
    let interactive = tty && !o.yes;
    let pkg_path = cwd.join("package.json");
    if !pkg_path.exists() {
        if cwd.join(FSCRIPTS).exists() {
            log("fscripts.md is already here. Run `fsr` to pick a task.");
        } else {
            log(
                "No package.json here. Run `fsr agents install` to start an fscripts.md with an Agent Guide.",
            );
        }
        return Ok(0);
    }
    let scripts = toc::package_scripts(cwd)?;
    if scripts.is_empty() && !cwd.join(FSCRIPTS).exists() {
        log(
            "package.json has no scripts. Run `fsr agents install` to start an fscripts.md with an Agent Guide.",
        );
        return Ok(0);
    }
    let added = convert(cwd, &scripts, !o.no_footer)?;
    if added.is_empty() {
        log("fscripts.md already has every package.json script.");
    } else {
        log(&format!(
            "\x1b[32m✔\x1b[39m fscripts.md: added {} task(s): {}",
            added.len(),
            added.join(", ")
        ));
    }
    let shims = o.shims
        || (interactive
            && ask(
                "Point package.json scripts at fsr (`npm run dev` → `fsr run dev`)? Teammates will need fsr installed",
                false,
            )?);
    if shims {
        let bodies = task_bodies(cwd);
        let r = pkg::edit_package_json(&pkg_path, |v| {
            pkg::shim_scripts(v, &|n| {
                bodies.iter().find(|(k, _)| k == n).map(|(_, b)| b.clone())
            })
        })?;
        report_shims(&r);
    }
    if o.dev_dep
        && pkg::edit_package_json(&pkg_path, |v| {
            pkg::add_dev_dep(v, env!("CARGO_PKG_VERSION"))
        })?
    {
        log("\x1b[32m✔\x1b[39m added fscr to devDependencies: run your package manager's install");
    }
    let badge = o.badge
        || (interactive && ask("Add a \"tasks: fscripts.md\" badge to the README?", false)?);
    if badge && let Some(readme) = pkg::find_readme(cwd) {
        let text = std::fs::read_to_string(&readme)?;
        if let Some(next) = pkg::with_badge(&text) {
            fsutil::write_atomic(&readme, next.as_bytes())?;
            log(&format!(
                "\x1b[32m✔\x1b[39m badge added to {}",
                readme.display()
            ));
        }
    }
    log("\nNext: run `fsr` to pick a task, and `fsr agents install` so AI agents use it too.");
    Ok(0)
}

/// `fsr sync`: add package.json scripts that fscripts.md lacks. `--check` only reports (exit 1).
pub fn cmd_sync(cwd: &Path, check: bool, yes: bool, tty: bool) -> Result<i32> {
    if !cwd.join("package.json").exists() {
        log("No package.json here: nothing to sync.");
        return Ok(0);
    }
    let scripts = toc::package_scripts(cwd)?;
    let md = std::fs::read_to_string(cwd.join(FSCRIPTS)).unwrap_or_default();
    let parsed = parse::parse(parse::strip_toc(&md));
    let items = sync::missing(&scripts, &parsed);
    let orphans = sync::orphan_shims(&scripts, &parsed);
    for o in &orphans {
        log(&format!(
            "\x1b[33m!\x1b[39m package.json `{o}` runs `fsr run {o}` but fscripts.md has no `## {o}` task"
        ));
    }
    if items.is_empty() {
        log("fscripts.md has every package.json script.");
        return Ok(i32::from(check && !orphans.is_empty()));
    }
    let names: Vec<&str> = items.iter().map(|(k, _)| k.as_str()).collect();
    log(&format!(
        "{} package.json script(s) missing from fscripts.md: {}",
        items.len(),
        names.join(", ")
    ));
    if check {
        log("Run `fsr sync` to add them.");
        return Ok(1);
    }
    if !yes && (!tty || !ask("Add them to fscripts.md?", true)?) {
        if !tty && !yes {
            log("Pass --yes to add them without a terminal.");
        }
        return Ok(0);
    }
    convert(cwd, &scripts, true)?;
    log(&format!("\x1b[32m✔\x1b[39m added {}", names.join(", ")));
    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ask_confirm_esc_answers_no() {
        let c = super::ask_confirm("Add a badge?", false);
        assert_eq!(c.question, "Add a badge?");
        assert!(c.esc_no && !c.default && !c.danger);
        assert!(super::ask_confirm("x", true).default);
    }

    fn project(scripts: &str) -> tempfile::TempDir {
        let d = tempfile::tempdir().unwrap();
        std::fs::write(
            d.path().join("package.json"),
            format!("{{\n  \"name\": \"x\",\n  \"scripts\": {scripts}\n}}\n"),
        )
        .unwrap();
        d
    }
    #[test]
    fn init_writes_fscripts_with_footer_and_shims() {
        let d = project(r#"{"dev": "next dev", "prepare": "husky", "lint": "eslint ."}"#);
        let o = InitOpts {
            yes: true,
            shims: true,
            ..Default::default()
        };
        assert_eq!(cmd_init(d.path(), &o, false).unwrap(), 0);
        let md = std::fs::read_to_string(d.path().join(FSCRIPTS)).unwrap();
        assert!(md.contains("## dev") && md.contains(sync::FOOTER_MARK));
        let pkg = crate::fsutil::read_json(&d.path().join("package.json")).unwrap();
        assert_eq!(pkg["scripts"]["dev"], "fsr run dev");
        assert_eq!(pkg["scripts"]["prepare"], "husky");
        // Re-running is a no-op: shims are recognised, nothing is duplicated.
        cmd_init(d.path(), &o, false).unwrap();
        let again = std::fs::read_to_string(d.path().join(FSCRIPTS)).unwrap();
        assert_eq!(md, again);
    }
    #[test]
    fn sync_check_fails_then_passes() {
        let d = project(r#"{"a": "echo a"}"#);
        std::fs::write(
            d.path().join(FSCRIPTS),
            "# X\n\n## b\n\n```bash\necho b\n```\n",
        )
        .unwrap();
        assert_eq!(cmd_sync(d.path(), true, false, false).unwrap(), 1);
        assert_eq!(cmd_sync(d.path(), false, true, false).unwrap(), 0);
        assert_eq!(cmd_sync(d.path(), true, false, false).unwrap(), 0);
        let md = std::fs::read_to_string(d.path().join(FSCRIPTS)).unwrap();
        assert!(md.contains("## a") && md.contains("## b"));
    }
    #[test]
    fn no_package_json_or_no_scripts_writes_nothing() {
        let d = tempfile::tempdir().unwrap();
        assert_eq!(cmd_sync(d.path(), true, false, false).unwrap(), 0);
        let d = project("{}");
        assert_eq!(cmd_init(d.path(), &InitOpts::default(), false).unwrap(), 0);
        assert!(!d.path().join(FSCRIPTS).exists());
    }
    #[test]
    fn sync_check_flags_orphan_shims() {
        let d = project(r#"{"a": "fsr run a"}"#);
        std::fs::write(d.path().join(FSCRIPTS), "# X\n").unwrap();
        assert_eq!(cmd_sync(d.path(), true, false, false).unwrap(), 1);
    }
}
