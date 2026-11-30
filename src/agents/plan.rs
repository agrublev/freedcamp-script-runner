//! What `install` and `uninstall` change, file by file, before anything is
//! written: `status` prints the install plan, the commands apply it.

use super::{FSCRIPTS, Opts, blocks, guide, hook, starter};
use anyhow::{Context, Result, bail};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

/// A file fsr touches: its text now and afterwards (`None` = absent/deleted).
pub(super) struct Step {
    pub file: &'static str,
    pub path: PathBuf,
    pub before: Option<String>,
    pub after: Option<String>,
    pub note: String,
    pub state: State,
    /// Unix mode for a file this step creates: shared repo files are 0644,
    /// personal settings 0600.
    pub mode: u32,
    /// Keep the old text as `<file>.bak` before changing it (settings files:
    /// they are re-serialized, not edited in place).
    pub backup: bool,
}

/// Label of the user-level settings file (the real path is in the note).
pub(super) const USER_SETTINGS: &str = "~/.claude/settings.json";

#[derive(Debug, PartialEq)]
pub(super) enum State {
    Normal,
    /// A symlink to another file fsr manages, whose block shows through it.
    Linked,
    /// fsr can't change this file safely; `note` says what to do instead.
    Problem,
}

impl Step {
    fn new(file: &'static str, path: PathBuf, before: Option<String>) -> Self {
        Step {
            file,
            path,
            after: before.clone(),
            before,
            note: String::new(),
            state: State::Normal,
            mode: 0o644,
            backup: false,
        }
    }
    pub fn changed(&self) -> bool {
        self.before != self.after
    }
    pub fn verb(&self) -> &'static str {
        match (&self.before, &self.after) {
            _ if !self.changed() => "unchanged",
            (None, Some(_)) => "created",
            (Some(_), None) => "removed",
            _ => "updated",
        }
    }
    /// Leave the file as it is and explain why.
    fn problem(mut self, note: &str) -> Self {
        self.after = self.before.clone();
        self.state = State::Problem;
        self.note = note.into();
        self
    }
}

const BROKEN: &str = "broken fsr:agents markers: delete them, then install again";

fn read(path: &Path) -> Result<Option<String>> {
    match std::fs::read_to_string(path) {
        Ok(s) => Ok(Some(s)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e).with_context(|| format!("reading {}", path.display())),
    }
}

fn is_symlink(p: &Path) -> bool {
    std::fs::symlink_metadata(p).is_ok_and(|m| m.file_type().is_symlink())
}

fn same_file(a: &Path, b: &Path) -> bool {
    match (std::fs::canonicalize(a), std::fs::canonicalize(b)) {
        (Ok(a), Ok(b)) => a == b,
        _ => false,
    }
}

/// Never write through or replace a symlink (`write_atomic` would swap the
/// link for a copy). One that points at another instruction file fsr fills
/// (`ln -s AGENTS.md CLAUDE.md`) already shows that file's block.
fn keep_symlink(s: Step, cwd: &Path) -> Step {
    if !s.changed() || s.state != State::Normal || !is_symlink(&s.path) {
        return s;
    }
    let targets: &[&str] = if s.file == "AGENTS.md" {
        &[]
    } else {
        &["AGENTS.md", "CLAUDE.md", "GEMINI.md"]
    };
    match targets
        .iter()
        .find(|t| **t != s.file && same_file(&s.path, &cwd.join(t)))
    {
        Some(t) => {
            let note = format!("symlink to {t}: shows its block");
            let mut s = s.problem(&note);
            s.state = State::Linked;
            s
        }
        None => s.problem("symlink: left alone, add fsr's lines to the file it points to"),
    }
}

/// AGENTS.md is a link to CLAUDE.md (`ln -s CLAUDE.md AGENTS.md`): the
/// AGENTS.md block then goes into CLAUDE.md, the file both agents read.
fn agents_is_claude(cwd: &Path) -> bool {
    let (agents, claude) = (cwd.join("AGENTS.md"), cwd.join("CLAUDE.md"));
    is_symlink(&agents) && !is_symlink(&claude) && same_file(&agents, &claude)
}

fn guide_step(cwd: &Path) -> Result<Step> {
    let path = cwd.join(FSCRIPTS);
    let Some(data) = read(&path)? else {
        bail!("No fscripts.md file found (run 'fsr generate' first)");
    };
    let mut s = Step::new(FSCRIPTS, path, Some(data.clone()));
    let body = crate::parse::strip_toc(&data);
    if let Some(g) = guide::find(body) {
        s.note = format!("# Agent Guide: {} rules", g.rules.len());
        return Ok(s);
    }
    let tasks = crate::parse::parse(body).all_tasks;
    let section = starter::starter(&starter::base_branch(cwd), &tasks);
    Ok(match starter::insert(&data, &section) {
        Some(out) => {
            s.after = Some(out);
            s.note = "# Agent Guide section with commit, branch and PR rules (edit them)".into();
            s
        }
        None => s.problem(
            "couldn't add # Agent Guide without changing your tasks: add the section by hand",
        ),
    })
}

fn agents_md_step(cwd: &Path) -> Result<Step> {
    let path = cwd.join("AGENTS.md");
    let s = Step::new("AGENTS.md", path.clone(), read(&path)?);
    if agents_is_claude(cwd) {
        let mut s = s.problem("symlink to CLAUDE.md: shows its block");
        s.state = State::Linked;
        return Ok(s);
    }
    let block = blocks::wrap(blocks::AGENTS_BODY);
    Ok(match s.before.as_deref() {
        Some(t) if blocks::is_broken(t) => s.problem(BROKEN),
        before => {
            let after = match before {
                Some(t) => blocks::upsert(t, &block),
                None => format!("{}\n\n{block}\n", blocks::AGENTS_TITLE),
            };
            Step {
                after: Some(after),
                note: "read by Codex, Grok, Cursor, Copilot, opencode, Amp…".into(),
                ..s
            }
        }
    })
}

/// CLAUDE.md / GEMINI.md: a block importing what the user's own text lacks.
/// With `agents_body`, the AGENTS.md instructions go in the block itself.
fn import_step(
    cwd: &Path,
    file: &'static str,
    imports: &[blocks::Import],
    agents_body: bool,
    agent: &str,
) -> Result<Step> {
    let path = cwd.join(file);
    let mut s = Step::new(file, path.clone(), read(&path)?);
    let text = s.before.clone().unwrap_or_default();
    if blocks::is_broken(&text) {
        return Ok(s.problem(BROKEN));
    }
    let missing = blocks::missing_imports(&text, imports);
    let body = match (agents_body, missing.is_empty()) {
        (true, true) => Some(blocks::AGENTS_BODY.to_string()),
        (true, false) => Some(format!(
            "{}\n\n{}",
            blocks::AGENTS_BODY,
            blocks::import_body(&missing)
        )),
        (false, true) => None,
        (false, false) => Some(blocks::import_body(&missing)),
    };
    s.after = match body {
        Some(b) => Some(blocks::upsert(&text, &blocks::wrap(&b))),
        None => without_block(s.before.as_deref()),
    };
    s.note = format!("imports AGENTS.md and fscripts.md for {agent}");
    Ok(s)
}

/// The text without fsr's block: `None` (delete) when nothing else is left.
fn without_block(text: Option<&str>) -> Option<String> {
    match text.and_then(blocks::remove) {
        Some(t) if blocks::is_leftover(&t) => None,
        Some(t) => Some(t),
        None => text.map(str::to_string),
    }
}

fn hook_step(path: PathBuf, install: bool, scope: hook::Scope) -> Result<Step> {
    let (file, hint) = match scope {
        hook::Scope::Project => (hook::SETTINGS, "fix it, or pass --no-hook"),
        hook::Scope::User => (USER_SETTINGS, "fix it first"),
    };
    let mut s = Step::new(file, path.clone(), read(&path)?);
    s.note = match scope {
        hook::Scope::Project => "SessionStart hook: Claude Code shows the summary on open".into(),
        hook::Scope::User => format!("SessionStart hook for every project ({})", path.display()),
    };
    if scope == hook::Scope::User {
        s.mode = 0o600;
    }
    let current: Value = match s.before.as_deref() {
        Some(t) if !t.trim().is_empty() => {
            serde_json::from_str(t).with_context(|| format!("parsing {file} ({hint})"))?
        }
        _ => json!({}),
    };
    // Only settings that hold something of the user's own are worth a backup.
    s.backup = hook::without_hook(current.clone())
        .as_object()
        .is_none_or(|m| !m.is_empty());
    let next = if install {
        hook::with_hook(current.clone(), scope).with_context(|| format!("updating {file}"))?
    } else {
        hook::without_hook(current.clone())
    };
    if next != current {
        // An emptied project file goes; the user's settings (maybe the target
        // of a dotfiles link) are kept as `{}`.
        s.after = match next.as_object() {
            Some(m) if m.is_empty() && scope == hook::Scope::Project => None,
            _ => Some(serde_json::to_string_pretty(&next)? + "\n"),
        };
    }
    Ok(s)
}

pub(super) fn install(cwd: &Path, o: &Opts) -> Result<Vec<Step>> {
    let linked = agents_is_claude(cwd);
    let claude_imports = if linked {
        &blocks::CLAUDE_IMPORTS[1..]
    } else {
        blocks::CLAUDE_IMPORTS
    };
    let mut steps = vec![
        guide_step(cwd)?,
        agents_md_step(cwd)?,
        import_step(cwd, "CLAUDE.md", claude_imports, linked, "Claude Code")?,
    ];
    if o.gemini || cwd.join("GEMINI.md").exists() {
        let imports = blocks::GEMINI_IMPORTS;
        steps.push(import_step(cwd, "GEMINI.md", imports, false, "Gemini CLI")?);
    }
    if !o.no_hook {
        let path = cwd.join(hook::SETTINGS);
        steps.push(hook_step(path, true, hook::Scope::Project)?);
    }
    Ok(steps.into_iter().map(|s| keep_symlink(s, cwd)).collect())
}

/// `--global`: only the hook in the user's Claude Code settings. A dotfiles
/// symlink stays a link: the file it points to is the one written.
pub(super) fn global(install: bool) -> Result<Vec<Step>> {
    let Some(path) = hook::user_settings_path() else {
        bail!("can't find your home folder: set HOME or CLAUDE_CONFIG_DIR");
    };
    let path = if is_symlink(&path) {
        std::fs::canonicalize(&path)
            .with_context(|| format!("following the symlink {}", path.display()))?
    } else {
        path
    };
    Ok(vec![hook_step(path, install, hook::Scope::User)?])
}

pub(super) fn uninstall(cwd: &Path, o: &Opts) -> Result<Vec<Step>> {
    let mut steps = Vec::new();
    for file in ["AGENTS.md", "CLAUDE.md", "GEMINI.md"] {
        let path = cwd.join(file);
        let s = Step::new(file, path.clone(), read(&path)?);
        steps.push(match s.before.as_deref() {
            Some(t) if blocks::is_broken(t) => s.problem(BROKEN),
            before => Step {
                after: without_block(before),
                ..s
            },
        });
    }
    if !o.no_hook {
        let path = cwd.join(hook::SETTINGS);
        steps.push(
            hook_step(path.clone(), false, hook::Scope::Project).unwrap_or_else(|e| {
                let s = Step::new(hook::SETTINGS, path, None);
                s.problem(&format!("{e:#}: remove the fsr hook entry by hand"))
            }),
        );
    }
    Ok(steps.into_iter().map(|s| keep_symlink(s, cwd)).collect())
}

#[cfg(unix)]
fn set_mode(path: &Path, mode: u32) -> Result<()> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode))?;
    Ok(())
}

#[cfg(not(unix))]
fn set_mode(_: &Path, _: u32) -> Result<()> {
    Ok(())
}

/// Write the plan. A failure names the files already changed.
pub(super) fn apply(steps: &[Step]) -> Result<()> {
    let mut done: Vec<&str> = Vec::new();
    for s in steps.iter().filter(|s| s.changed()) {
        if let (true, Some(old)) = (s.backup, &s.before) {
            let bak = std::path::PathBuf::from(format!("{}.bak", s.path.display()));
            crate::fsutil::write_atomic(&bak, old.as_bytes())
                .with_context(|| format!("backing up {} to {}", s.file, bak.display()))?;
        }
        let r = match &s.after {
            Some(t) => crate::fsutil::write_atomic(&s.path, t.as_bytes()).and_then(|_| {
                if s.before.is_none() {
                    set_mode(&s.path, s.mode)
                } else {
                    Ok(())
                }
            }),
            None => std::fs::remove_file(&s.path).map_err(Into::into),
        };
        r.with_context(|| match done.as_slice() {
            [] => format!("{} {}", s.verb(), s.file),
            d => format!(
                "{} {} (already changed: {})",
                s.verb(),
                s.file,
                d.join(", ")
            ),
        })?;
        done.push(s.file);
    }
    Ok(())
}
