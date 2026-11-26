//! Writing an `# Agent Guide` for `fsr agents install`: the starter text
//! (main branch and matching tasks detected) and putting it into fscripts.md
//! without changing anything else.

use super::guide::{find, h1s};
use crate::parse::{AGENT_GUIDE, Task};
use std::path::Path;

/// Requests agents get asked for: (wording, task names, caveat).
const REQUESTS: &[(&str, &[&str], &str)] = &[
    ("start the app", &["start", "dev", "serve"], ""),
    ("run the tests", &["test"], ""),
    ("build", &["build"], ""),
    (
        "release",
        &["release"],
        " (only when asked; confirm the version bump first)",
    ),
    ("deploy", &["deploy"], " (only when asked)"),
];

/// First task without an env profile named `kw` (preferred) or `kw:…`.
fn task_for<'a>(tasks: &'a [Task], kws: &[&str]) -> Option<&'a Task> {
    let plain = || tasks.iter().filter(|t| t.env.is_none());
    kws.iter()
        .find_map(|kw| plain().find(|t| t.name == *kw))
        .or_else(|| {
            kws.iter().find_map(|kw| {
                plain().find(|t| {
                    t.name
                        .strip_prefix(kw)
                        .is_some_and(|rest| rest.starts_with(':'))
                })
            })
        })
}

/// A starter `# Agent Guide` for a project that merges into `base`.
pub fn starter(base: &str, tasks: &[Task]) -> String {
    let lines: Vec<String> = REQUESTS
        .iter()
        .filter_map(|(ask, kws, note)| {
            task_for(tasks, kws).map(|t| format!("- {ask}: `fsr run {}`{note}", t.name))
        })
        .collect();
    let requests = if lines.is_empty() {
        "Pick the task that matches the request (start, test, build, release, deploy).".to_string()
    } else {
        format!("When the user asks to:\n\n{}", lines.join("\n"))
    };
    format!(
        "# {AGENT_GUIDE}

Rules for AI coding agents (Claude Code, Codex, Grok, Gemini, Cursor…) working in this repo. Edit them to match how your team works: `fsr agents install` points the agents here, and every other section of this file is a group of runnable tasks.

## Commits

Use Conventional Commits (`feat:`, `fix:`, `docs:`, `refactor:`, `chore:`…) with a short imperative subject. Commit only when the user asks: stage the files you changed by name with `git add` and write the message yourself.

## Branches

Never commit directly to `{base}`. Start every new feature or fix on its own branch off `{base}`, named `feat/<topic>` or `fix/<topic>`.

## Pull requests

Open a pull request into `{base}` when a branch is ready, and never merge it yourself. Use `gh pr create --base {base} --fill`.

## Running tasks

Run tasks with `fsr run <task>` instead of retyping their commands. {requests}

## Releases and deploys

Only when the user explicitly asks. Confirm the target and the version bump before running anything.
"
    )
}

const TOC_END: &str = "<!-- end toc -->";

/// True for what `fsr toc` writes above its marker: only `- [title](#…)` lines.
fn is_generated_toc(list: &str) -> bool {
    list.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .all(|l| ["- [", "* [", "+ ["].iter().any(|p| l.starts_with(p)) && l.contains("](#"))
}

/// The tasks fsr sees in a whole fscripts.md, with everything that matters.
fn tasks_of(data: &str) -> Vec<(String, String, Option<String>, String)> {
    crate::parse::parse(crate::parse::strip_toc(data))
        .all_tasks
        .into_iter()
        .map(|t| (t.name, t.script, t.env, t.category))
        .collect()
}

/// `data` (a whole fscripts.md) with `section` added just before its first
/// top-level `#` heading (tasks above it stay root tasks), or at the end when
/// there is none. A TOC that `fsr toc` generated is refreshed to list the
/// section; any other text is kept byte for byte. `None` when that would
/// change the tasks fsr sees (for example a second `<!-- end toc -->`).
pub fn insert(data: &str, section: &str) -> Option<String> {
    if data.matches(TOC_END).count() > 1 {
        return None;
    }
    let nl = super::blocks::newline(data);
    let blank = format!("{nl}{nl}");
    let section = section.trim_end().replace('\n', nl);
    let (head, body) = match data.find(TOC_END) {
        Some(m) => data.split_at(m + TOC_END.len()),
        None => ("", data),
    };
    let (pre, post) = match h1s(body).first() {
        Some(&(at, _)) => body.split_at(at),
        None => (body, ""),
    };
    let sep: &str = if pre.trim().is_empty() || pre.ends_with(&blank) {
        ""
    } else if pre.ends_with('\n') {
        nl
    } else {
        &blank
    };
    let tail: &str = if post.is_empty() { nl } else { &blank };
    let body = format!("{pre}{sep}{section}{tail}{post}");
    let head = match head.strip_suffix(TOC_END) {
        Some(list) if is_generated_toc(list) => {
            format!("{}{nl}{TOC_END}", crate::toc::toc(&body).replace('\n', nl))
        }
        _ => head.to_string(),
    };
    let out = format!("{head}{body}");
    let ok = tasks_of(&out) == tasks_of(data) && find(crate::parse::strip_toc(&out)).is_some();
    ok.then_some(out)
}

/// The branch features merge into: origin's HEAD, else the first existing
/// Development / development / develop / main / master, else the current
/// branch, else main. Names a shell would treat specially fall back to main.
pub fn base_branch(cwd: &Path) -> String {
    let git = |args: &[&str]| {
        crate::release::capture("git", args, cwd)
            .ok()
            .filter(|s| !s.is_empty())
    };
    let safe = |b: &str| {
        !b.is_empty()
            && !b.starts_with('-')
            && b.chars()
                .all(|c| c.is_ascii_alphanumeric() || "._/-".contains(c))
    };
    let origin = git(&[
        "symbolic-ref",
        "--quiet",
        "--short",
        "refs/remotes/origin/HEAD",
    ]);
    if let Some(b) = origin
        .as_deref()
        .map(|r| r.strip_prefix("origin/").unwrap_or(r))
        && safe(b)
    {
        return b.to_string();
    }
    // Exact names: `rev-parse refs/heads/X` matches any case on macOS/Windows.
    let local = git(&["for-each-ref", "--format=%(refname:short)", "refs/heads/"]);
    let local: Vec<&str> = local.as_deref().map_or(Vec::new(), |l| l.lines().collect());
    for b in ["Development", "development", "develop", "main", "master"] {
        if local.contains(&b) {
            return b.into();
        }
    }
    git(&["symbolic-ref", "--quiet", "--short", "HEAD"])
        .filter(|b| safe(b))
        .unwrap_or_else(|| "main".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn task(name: &str, env: Option<&str>) -> Task {
        Task {
            name: name.into(),
            env: env.map(Into::into),
            ..Default::default()
        }
    }

    #[test]
    fn starter_maps_requests_to_tasks() {
        let tasks = [
            task("start:web", None),
            task("dev", None),
            task("test:watch", None),
            task("test", None),
            task("release", None),
            task("deploy", Some("prod")),
        ];
        let s = starter("Development", &tasks);
        assert!(s.contains("- start the app: `fsr run dev`"), "{s}");
        assert!(s.contains("- run the tests: `fsr run test`"), "{s}");
        assert!(
            s.contains("- release: `fsr run release` (only when asked"),
            "{s}"
        );
        assert!(!s.contains("- deploy:") && !s.contains("- build:"), "{s}");
        assert!(s.contains("Never commit directly to `Development`."));
        let g = find(&s).unwrap();
        let titles: Vec<&str> = g.rules.iter().map(|r| r.title.as_str()).collect();
        assert_eq!(
            titles,
            [
                "Commits",
                "Branches",
                "Pull requests",
                "Running tasks",
                "Releases and deploys"
            ]
        );
        assert!(g.rules.iter().all(|r| !r.digest.is_empty()));
        assert!(crate::parse::parse(&s).all_tasks.is_empty());
        let none = starter("main", &[]);
        assert!(none.contains("Pick the task that matches the request"));
    }

    const HI: &str = "# Agent Guide\n\nHi.\n";

    #[test]
    fn insert_goes_before_the_first_category() {
        let plain = "# Build\n\n## build\n\n```bash\nmake\n```\n";
        assert_eq!(insert(plain, HI).unwrap(), format!("{HI}\n{plain}"));
        let root = "## start\n\n```bash\na\n```\n\n# Build\n\n## build\n\n```bash\nb\n```\n";
        assert_eq!(
            insert(root, HI).unwrap(),
            "## start\n\n```bash\na\n```\n\n# Agent Guide\n\nHi.\n\n# Build\n\n## build\n\n```bash\nb\n```\n",
            "root tasks stay root tasks"
        );
        let flat = "## start\n\n```bash\na\n```\n";
        assert_eq!(insert(flat, HI).unwrap(), format!("{flat}\n{HI}"));
        let bom = "\u{feff}# Build\n\n## build\n\n```bash\nb\n```\n\n# Test\n\n## test\n\n```bash\nt\n```\n";
        let out = insert(bom, HI).unwrap();
        assert_eq!(tasks_of(&out), tasks_of(bom));
        assert!(out.starts_with('\u{feff}'));
        let crlf = "# Build\r\n\r\n## build\r\n";
        assert_eq!(
            insert(crlf, HI).unwrap(),
            format!("# Agent Guide\r\n\r\nHi.\r\n\r\n{crlf}")
        );
        assert_eq!(insert("", HI).unwrap(), HI);
        let open_fence = "# Build\n\n## build\n\n```bash\nmake\n";
        assert!(
            insert("## x\n\n```bash\nmake\n", HI).is_none(),
            "{open_fence}"
        );
    }

    #[test]
    fn insert_refreshes_only_a_generated_toc() {
        let plain = "# Build\n\n## build\n\n```bash\nmake\n```\n";
        let generated = format!("{}\n", crate::toc::with_toc(plain));
        let out = insert(&generated, HI).unwrap();
        assert!(
            out.starts_with("- [Agent Guide](#agent-guide)\n- [Build](#build)\n"),
            "{out}"
        );
        assert!(out.ends_with("make\n```\n"), "final newline kept: {out:?}");
        assert_eq!(tasks_of(&out), tasks_of(&generated));

        let notes = format!("# My scripts\n\nTeam notes.\n<!-- end toc -->\n\n{plain}");
        let out = insert(&notes, HI).unwrap();
        assert_eq!(
            out,
            format!("# My scripts\n\nTeam notes.\n<!-- end toc -->\n\n{HI}\n{plain}")
        );

        let two = format!("{generated}\nSee the `<!-- end toc -->` marker.\n");
        assert_eq!(insert(&two, HI), None, "two markers: refuse");
    }

    #[test]
    fn base_branch_prefers_known_branches() {
        let d = tempfile::tempdir().unwrap();
        assert_eq!(base_branch(d.path()), "main");
        if std::process::Command::new("git")
            .arg("--version")
            .output()
            .is_err()
        {
            return;
        }
        let git = |args: &[&str]| crate::release::run("git", args, d.path()).unwrap();
        git(&["init", "-q", "-b", "feature/x"]);
        assert_eq!(base_branch(d.path()), "feature/x");
        git(&[
            "-c",
            "user.email=a@b",
            "-c",
            "user.name=a",
            "-c",
            "commit.gpgsign=false",
            "commit",
            "-q",
            "--allow-empty",
            "-m",
            "x",
        ]);
        git(&["branch", "development"]);
        assert_eq!(base_branch(d.path()), "development", "exact case");
        git(&["branch", "-D", "development"]);
        git(&["checkout", "-q", "-b", "x;rm"]);
        assert_eq!(base_branch(d.path()), "main", "unsafe name");
    }
}
