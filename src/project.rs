//! Finding fscripts.md (this folder, a parent, or a nested folder) and
//! resolving a task name to the task and the folder it runs in.

use crate::parse::{self, Parsed, Task};
use anyhow::{Result, bail};
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;

pub const FILE: &str = "fscripts.md";

/// What to tell someone who has no fscripts.md yet.
pub const MISSING: &str = "No fscripts.md file found in this folder or a parent folder.\n  \
Create one with `fsr init` (it imports package.json scripts, a justfile, a Makefile or a Taskfile when it finds one).";

/// The nearest folder holding fscripts.md: `start`, then its parents, up to
/// the top of the git repository `start` is in (or the filesystem root).
pub fn discover(start: &Path) -> Option<PathBuf> {
    let mut dir = Some(start);
    while let Some(d) = dir {
        if d.join(FILE).is_file() {
            return Some(d.to_path_buf());
        }
        if d.join(".git").exists() {
            return None;
        }
        dir = d.parent();
    }
    None
}

/// Folders below `root` (not `root` itself) that hold their own fscripts.md.
pub fn nested(root: &Path) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = walkdir::WalkDir::new(root)
        .max_depth(7)
        .into_iter()
        .filter_entry(
            |e| !matches!(e.file_name().to_str(), Some(n) if crate::glob::SKIP_DIRS.contains(&n)),
        )
        .filter_map(|e| e.ok())
        .filter(|e| e.depth() >= 2 && e.file_type().is_file() && e.file_name() == FILE)
        .filter_map(|e| Some(e.path().parent()?.strip_prefix(root).ok()?.to_path_buf()))
        .collect();
    out.sort();
    out
}

/// One fscripts.md, read for a profile.
#[derive(Debug, Default)]
pub struct Project {
    /// The folder holding fscripts.md; tasks run here.
    pub root: PathBuf,
    /// Tasks visible with the active profile.
    pub parsed: Parsed,
    /// Every task in the file, whatever its profile.
    pub all: Parsed,
    /// `.env` (+ `.env.<profile>`) from `root`.
    pub dotenv: Vec<(String, String)>,
}

impl Project {
    pub fn load(root: &Path, profile: Option<&str>) -> Result<Option<Project>> {
        let Some(all) = parse::parse_script_file(root, None)? else {
            return Ok(None);
        };
        let parsed = match profile {
            Some(p) => parse::filter_by_env(&all, p),
            None => all.clone(),
        };
        Ok(Some(Project {
            root: root.to_path_buf(),
            parsed,
            all,
            dotenv: crate::vars::load_dotenv(root, profile),
        }))
    }

    pub fn file(&self) -> PathBuf {
        self.root.join(FILE)
    }

    /// Profile names used in the file, in order of appearance.
    pub fn profiles(&self) -> Vec<String> {
        let mut v: Vec<String> = Vec::new();
        for e in self.all.all_tasks.iter().filter_map(|t| t.env.clone()) {
            if !v.contains(&e) {
                v.push(e);
            }
        }
        v
    }
}

/// A task ready to run: where it lives and what the command line gave it.
#[derive(Debug, Clone)]
pub struct Unit {
    pub task: Task,
    pub project: Rc<Project>,
    pub args: Vec<String>,
}

impl Unit {
    /// Identity for "run each dependency once".
    pub fn key(&self) -> (PathBuf, String, Option<String>) {
        (
            self.project.root.clone(),
            self.task.name.clone(),
            self.task.env.clone(),
        )
    }
}

/// Edit distance, for "did you mean".
fn distance(a: &str, b: &str) -> usize {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.iter().enumerate() {
        let mut prev = row[0];
        row[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            let cur = row[j + 1];
            row[j + 1] = (prev + usize::from(ca != cb)).min(row[j] + 1).min(cur + 1);
            prev = cur;
        }
    }
    row[b.len()]
}

/// Task names close to `name`, best first.
pub fn suggestions(name: &str, tasks: &[Task]) -> Vec<String> {
    let lower = name.to_lowercase();
    let mut scored: Vec<(usize, &str)> = tasks
        .iter()
        .filter_map(|t| {
            let n = t.name.to_lowercase();
            let d = distance(&lower, &n);
            let near = d <= (lower.chars().count() / 3).max(2);
            let part = lower.len() >= 3 && (n.contains(&lower) || lower.contains(&n));
            (near || part).then_some((d, t.name.as_str()))
        })
        .collect();
    scored.sort();
    let mut out: Vec<String> = Vec::new();
    for (_, n) in scored {
        if !out.iter().any(|o| o == n) {
            out.push(n.to_string());
        }
    }
    out.truncate(3);
    out
}

/// The main fscripts.md plus the nested ones tasks refer to.
pub struct Workspace {
    pub main: Rc<Project>,
    profile: Option<String>,
    nested: RefCell<Vec<Rc<Project>>>,
}

impl Workspace {
    pub fn new(main: Project, profile: Option<String>) -> Self {
        Workspace {
            main: Rc::new(main),
            profile,
            nested: RefCell::new(Vec::new()),
        }
    }

    fn nested_project(&self, root: &Path) -> Result<Option<Rc<Project>>> {
        if let Some(p) = self.nested.borrow().iter().find(|p| p.root == root) {
            return Ok(Some(p.clone()));
        }
        let Some(p) = Project::load(root, self.profile.as_deref())? else {
            return Ok(None);
        };
        let p = Rc::new(p);
        self.nested.borrow_mut().push(p.clone());
        Ok(Some(p))
    }

    /// Find `name` in `from`'s file. `folder/task` is a task of the
    /// fscripts.md in `folder` (relative to `from`'s folder).
    pub fn resolve(&self, name: &str, from: &Rc<Project>) -> Result<Unit> {
        let unit = |task: &Task, project: &Rc<Project>| Unit {
            task: task.clone(),
            project: project.clone(),
            args: Vec::new(),
        };
        let found: Vec<&Task> = from
            .parsed
            .all_tasks
            .iter()
            .filter(|t| t.name == name)
            .collect();
        if let Some(first) = found.first() {
            warn_ambiguous(name, &found);
            return Ok(unit(first, from));
        }
        if let Some((dir, task)) = name.rsplit_once('/')
            && !dir.is_empty()
            && let Some(p) = self.nested_project(&from.root.join(dir))?
        {
            let found: Vec<&Task> = p
                .parsed
                .all_tasks
                .iter()
                .filter(|t| t.name == task)
                .collect();
            if let Some(first) = found.first() {
                warn_ambiguous(task, &found);
                return Ok(unit(first, &p));
            }
            bail!("{}", not_found(task, &p, self.profile.as_deref()));
        }
        bail!("{}", not_found(name, from, self.profile.as_deref()))
    }
}

fn warn_ambiguous(name: &str, found: &[&Task]) {
    if found.len() < 2 {
        return;
    }
    let mut envs: Vec<&str> = Vec::new();
    for t in found {
        let e = t.env.as_deref().unwrap_or("no env");
        if !envs.contains(&e) {
            envs.push(e);
        }
    }
    if envs.len() > 1 {
        eprintln!(
            "\x1b[33mwarning:\x1b[0m task '{name}' is defined for {}; running the first ({}). Pass --env <name> to choose.",
            envs.join(", "),
            envs[0]
        );
    } else {
        eprintln!(
            "\x1b[33mwarning:\x1b[0m task '{name}' is defined {} times; running the first.",
            found.len()
        );
    }
}

/// "Task not found" plus what to do about it.
pub fn not_found(name: &str, p: &Project, profile: Option<&str>) -> String {
    let mut msg = format!("Task not found: {name}");
    let visible = &p.parsed.all_tasks;
    if let Some(profile) = profile {
        let elsewhere: Vec<&str> = p
            .all
            .all_tasks
            .iter()
            .filter(|t| t.name == name)
            .map(|t| t.env.as_deref().unwrap_or("no env"))
            .collect();
        if !elsewhere.is_empty() {
            msg.push_str(&format!(
                "\n  '{name}' exists, but not for --env {profile} (it is under: {}).",
                elsewhere.join(", ")
            ));
        }
        if visible.is_empty() {
            let known = p.profiles();
            msg.push_str(&format!(
                "\n  No task is tagged for env '{profile}'. Profiles in this file: {}.",
                if known.is_empty() {
                    "none".to_string()
                } else {
                    known.join(", ")
                }
            ));
            return msg;
        }
    }
    if visible.is_empty() {
        msg.push_str(
            "\n  fscripts.md has no tasks yet. Add a `## task-name` heading with a code block under it.",
        );
        return msg;
    }
    let close = suggestions(name, visible);
    if !close.is_empty() {
        msg.push_str(&format!("\n  Did you mean: {}?", close.join(", ")));
    }
    let mut names: Vec<&str> = Vec::new();
    for t in visible {
        if !names.contains(&t.name.as_str()) {
            names.push(&t.name);
        }
    }
    let shown: Vec<&str> = names.iter().take(12).copied().collect();
    msg.push_str(&format!(
        "\n  Tasks: {}{}",
        shown.join(", "),
        if names.len() > shown.len() {
            format!(" … ({} more)", names.len() - shown.len())
        } else {
            String::new()
        }
    ));
    msg.push_str("\n  Run `fsr list` to see them with their descriptions.");
    msg
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(dir: &Path, rel: &str, body: &str) {
        let p = dir.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, body).unwrap();
    }
    const MD: &str = "# G\n\n## build\n\n```bash\necho b\n```\n\n## build:prod\n\n```bash\necho p\n```\n\n## [env:staging]\n\n## push\n\n```bash\necho s\n```\n";

    #[test]
    fn discovers_in_parents_but_not_past_the_repo() {
        let d = tempfile::tempdir().unwrap();
        write(d.path(), "fscripts.md", MD);
        write(d.path(), "a/b/c/x.txt", "");
        assert_eq!(discover(&d.path().join("a/b/c")).unwrap(), d.path());
        assert_eq!(discover(d.path()).unwrap(), d.path());
        std::fs::create_dir_all(d.path().join("a/b/.git")).unwrap();
        assert!(
            discover(&d.path().join("a/b/c")).is_none(),
            "stops at the repository root"
        );
        write(d.path(), "a/b/fscripts.md", MD);
        assert_eq!(
            discover(&d.path().join("a/b/c")).unwrap(),
            d.path().join("a/b")
        );
    }

    #[test]
    fn nested_files_are_listed_and_resolved() {
        let d = tempfile::tempdir().unwrap();
        write(d.path(), "fscripts.md", MD);
        write(
            d.path(),
            "packages/web/fscripts.md",
            "# W\n\n## dev\n\n```bash\necho w\n```\n",
        );
        write(d.path(), "node_modules/x/fscripts.md", MD);
        assert_eq!(nested(d.path()), [PathBuf::from("packages/web")]);
        let ws = Workspace::new(Project::load(d.path(), None).unwrap().unwrap(), None);
        let u = ws.resolve("packages/web/dev", &ws.main).unwrap();
        assert_eq!(u.task.script, "echo w");
        assert_eq!(u.project.root, d.path().join("packages/web"));
        let e = ws.resolve("packages/web/nope", &ws.main).unwrap_err();
        assert!(e.to_string().contains("Tasks: dev"), "{e}");
        assert!(ws.resolve("packages/none/dev", &ws.main).is_err());
    }

    #[test]
    fn not_found_suggests_and_lists() {
        let d = tempfile::tempdir().unwrap();
        write(d.path(), "fscripts.md", MD);
        let p = Project::load(d.path(), None).unwrap().unwrap();
        let m = not_found("biuld", &p, None);
        assert!(m.starts_with("Task not found: biuld"), "{m}");
        assert!(m.contains("Did you mean: build"), "{m}");
        assert!(m.contains("Tasks: build, build:prod, push"), "{m}");
        assert!(m.contains("fsr list"), "{m}");
        let staging = Project::load(d.path(), Some("staging")).unwrap().unwrap();
        let m = not_found("build", &staging, Some("staging"));
        assert!(
            m.contains("not for --env staging") && m.contains("no env"),
            "{m}"
        );
        let nope = Project::load(d.path(), Some("nope")).unwrap().unwrap();
        let m = not_found("x", &nope, Some("nope"));
        assert!(m.contains("Profiles in this file: staging"), "{m}");
        assert_eq!(p.profiles(), ["staging"]);
    }

    #[test]
    fn empty_file_says_how_to_add_a_task() {
        let d = tempfile::tempdir().unwrap();
        write(d.path(), "fscripts.md", "");
        let p = Project::load(d.path(), None).unwrap().unwrap();
        assert!(not_found("x", &p, None).contains("has no tasks yet"));
    }
}
