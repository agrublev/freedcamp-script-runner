//! `fsr init`: write a starter fscripts.md, or build one from what the
//! project already has (package.json scripts, a justfile, a Makefile, a
//! Taskfile). Each importer fills an [`Imported`]; one renderer writes it.

pub mod just;
pub mod make;
pub mod package;
pub mod taskfile;

use anyhow::{Context, Result, bail};
use std::path::{Path, PathBuf};

/// A task read from another tool's file.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ImportedTask {
    pub name: String,
    pub description: String,
    pub requires: Vec<String>,
    pub dir: Option<String>,
    pub env: Vec<(String, String)>,
    /// `name` or `name=default`, as written on an `args:` line.
    pub args: Vec<String>,
    pub sources: Vec<String>,
    pub generates: Vec<String>,
    pub lang: String,
    pub script: String,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Imported {
    /// File-wide variables (the ` ```env ` block).
    pub vars: Vec<(String, String)>,
    /// Groups in order, each with its tasks.
    pub groups: Vec<(String, Vec<ImportedTask>)>,
    /// What could not be carried over, told to the user after the import.
    pub notes: Vec<String>,
}

impl Imported {
    pub fn push(&mut self, group: &str, task: ImportedTask) {
        match self.groups.iter_mut().find(|(g, _)| g == group) {
            Some((_, tasks)) => tasks.push(task),
            None => self.groups.push((group.to_string(), vec![task])),
        }
    }
    pub fn task_count(&self) -> usize {
        self.groups.iter().map(|(_, t)| t.len()).sum()
    }
}

fn env_value(v: &str) -> String {
    if v.is_empty() || v.contains(char::is_whitespace) || v.contains(['"', '\'', '#']) {
        format!("\"{}\"", v.replace('"', "\\\""))
    } else {
        v.to_string()
    }
}

/// A fence longer than any run of backticks in the script.
fn fence(script: &str) -> String {
    let mut longest = 0;
    let mut run = 0;
    for c in script.chars() {
        run = if c == '`' { run + 1 } else { 0 };
        longest = longest.max(run);
    }
    "`".repeat(longest.max(2) + 1)
}

/// The fscripts.md text for an import.
pub fn render(i: &Imported) -> String {
    let mut md = String::new();
    if !i.vars.is_empty() {
        md.push_str("```env\n");
        for (k, v) in &i.vars {
            md.push_str(&format!("{k}={}\n", env_value(v)));
        }
        md.push_str("```\n\n");
    }
    for (group, tasks) in &i.groups {
        md.push_str(&format!("# {group}\n"));
        for t in tasks {
            md.push_str(&format!("\n## {}\n\n", t.name));
            if !t.description.trim().is_empty() {
                md.push_str(&format!("{}\n\n", t.description.trim()));
            }
            let mut settings = Vec::new();
            if !t.requires.is_empty() {
                settings.push(format!("requires: {}", t.requires.join(", ")));
            }
            if let Some(d) = &t.dir {
                settings.push(format!("dir: {d}"));
            }
            if !t.env.is_empty() {
                let pairs: Vec<String> = t
                    .env
                    .iter()
                    .map(|(k, v)| format!("{k}={}", env_value(v)))
                    .collect();
                settings.push(format!("env: {}", pairs.join(" ")));
            }
            if !t.args.is_empty() {
                settings.push(format!("args: {}", t.args.join(", ")));
            }
            if !t.sources.is_empty() {
                settings.push(format!("sources: {}", t.sources.join(", ")));
            }
            if !t.generates.is_empty() {
                settings.push(format!("generates: {}", t.generates.join(", ")));
            }
            if !settings.is_empty() {
                md.push_str(&format!("{}\n\n", settings.join("\n")));
            }
            let f = fence(&t.script);
            md.push_str(&format!("{f}{}\n{}\n{f}\n", t.lang, t.script.trim_end()));
        }
        md.push('\n');
    }
    md.trim_end().to_string() + "\n"
}

/// What `fsr init` writes when there is nothing to import.
pub const STARTER: &str = r#"# Development

Everyday tasks. Run one with `fsr run <task>`, or type `fsr` to pick from a list.

## hello

Prints a greeting. Replace it with your first real task.

```bash
echo "Hello from fsr! Edit fscripts.md to add your own tasks."
```

## hello:you

Shows how a task takes an argument: `fsr run hello:you Ada`.

args: name=world

```bash
echo "Hello, $name!"
```
"#;

/// The files `fsr init` knows how to read, in the order it looks for them.
const SOURCES: &[(&str, Kind)] = &[
    ("justfile", Kind::Just),
    ("Justfile", Kind::Just),
    (".justfile", Kind::Just),
    ("Taskfile.yml", Kind::Taskfile),
    ("Taskfile.yaml", Kind::Taskfile),
    ("taskfile.yml", Kind::Taskfile),
    ("taskfile.yaml", Kind::Taskfile),
    ("Makefile", Kind::Make),
    ("makefile", Kind::Make),
    ("GNUmakefile", Kind::Make),
    ("package.json", Kind::Package),
];

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Kind {
    Just,
    Taskfile,
    Make,
    Package,
}

pub fn kind_of(path: &Path) -> Option<Kind> {
    let name = path.file_name()?.to_string_lossy().to_string();
    SOURCES
        .iter()
        .find(|(n, _)| n.eq_ignore_ascii_case(&name))
        .map(|(_, k)| *k)
        .or_else(|| name.ends_with(".just").then_some(Kind::Just))
        .or_else(|| name.ends_with(".mk").then_some(Kind::Make))
}

pub fn import_file(path: &Path) -> Result<Imported> {
    let Some(kind) = kind_of(path) else {
        bail!(
            "don't know how to import {}: fsr reads package.json, a justfile, a Makefile or a Taskfile.yml",
            path.display()
        );
    };
    let text =
        std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
    match kind {
        Kind::Just => Ok(just::import(&text)),
        Kind::Make => Ok(make::import(&text)),
        Kind::Taskfile => taskfile::import(&text),
        Kind::Package => package::import(&text),
    }
    .with_context(|| format!("importing {}", path.display()))
}

/// The first importable file in `dir` that yields at least one task.
pub fn detect(dir: &Path) -> Option<(PathBuf, Imported)> {
    let mut seen: Vec<PathBuf> = Vec::new();
    for (name, _) in SOURCES {
        let p = dir.join(name);
        if !p.is_file() {
            continue;
        }
        // Case-insensitive filesystems list `Makefile` and `makefile` as one.
        let real = std::fs::canonicalize(&p).unwrap_or_else(|_| p.clone());
        if seen.contains(&real) {
            continue;
        }
        seen.push(real);
        if let Ok(i) = import_file(&p)
            && i.task_count() > 0
        {
            return Some((p, i));
        }
    }
    None
}

/// `fsr init [--from <file>] [--starter] [--yes]`.
pub fn cmd_init(dir: &Path, from: Option<&Path>, starter: bool, yes: bool) -> Result<()> {
    let target = dir.join(crate::project::FILE);
    if target.exists()
        && !yes
        && !crate::ui::confirm(
            "fscripts.md already exists. Overwrite it?",
            false,
            "pass --yes (-y) to overwrite it",
        )?
    {
        eprintln!("Left fscripts.md as it is.");
        return Ok(());
    }
    let source = match (starter, from) {
        (true, _) => None,
        (false, Some(f)) => {
            let p = if f.is_absolute() {
                f.to_path_buf()
            } else {
                dir.join(f)
            };
            Some((p.clone(), import_file(&p)?))
        }
        (false, None) => detect(dir),
    };
    match &source {
        Some((path, imported)) => {
            if imported.task_count() == 0 {
                bail!("{} has no tasks to import", path.display());
            }
            crate::fsutil::write_atomic(&target, render(imported).as_bytes())?;
            eprintln!(
                "Created fscripts.md with {} task(s) from {}.",
                imported.task_count(),
                path.file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_default()
            );
            for n in &imported.notes {
                eprintln!("  note: {n}");
            }
        }
        None => {
            crate::fsutil::write_atomic(&target, STARTER.as_bytes())?;
            eprintln!("Created fscripts.md with two example tasks.");
        }
    }
    eprintln!("Next:");
    eprintln!("  fsr              pick a task from a list");
    eprintln!("  fsr list         see every task with its description");
    eprintln!("  fsr run <task>   run one");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn starter_parses_and_runs_as_documented() {
        let p = crate::parse::parse(STARTER);
        let names: Vec<&str> = p.all_tasks.iter().map(|t| t.name.as_str()).collect();
        assert_eq!(names, ["hello", "hello:you"]);
        assert_eq!(p.categories[0].name, "Development");
        assert_eq!(p.all_tasks[1].args[0].default.as_deref(), Some("world"));
        assert!(crate::parse::lint(&p).is_empty());
    }

    #[test]
    fn render_round_trips_through_the_parser() {
        let mut i = Imported {
            vars: vec![("APP".into(), "my app".into())],
            ..Default::default()
        };
        i.push(
            "Build",
            ImportedTask {
                name: "bundle".into(),
                description: "Bundles.".into(),
                requires: vec!["clean".into()],
                dir: Some("web".into()),
                env: vec![("MODE".into(), "prod build".into())],
                args: vec!["target".into(), "tag=latest".into()],
                sources: vec!["src/**".into()],
                generates: vec!["dist/app.js".into()],
                lang: "bash".into(),
                script: "echo ```nested```\n".into(),
            },
        );
        let md = render(&i);
        let p = crate::parse::parse(&md);
        assert_eq!(p.vars, vec![("APP".to_string(), "my app".to_string())]);
        let t = &p.all_tasks[0];
        assert_eq!(t.description, "Bundles.");
        assert_eq!(t.requires, ["clean"]);
        assert_eq!(t.dir.as_deref(), Some("web"));
        assert_eq!(t.vars, vec![("MODE".to_string(), "prod build".to_string())]);
        assert_eq!(t.args.len(), 2);
        assert_eq!(t.sources, ["src/**"]);
        assert_eq!(t.generates, ["dist/app.js"]);
        assert_eq!(t.script, "echo ```nested```");
        assert_eq!(t.category, "Build");
    }

    #[test]
    fn detects_the_first_importable_file() {
        let d = tempfile::tempdir().unwrap();
        assert!(detect(d.path()).is_none());
        std::fs::write(
            d.path().join("package.json"),
            r#"{"scripts":{"build":"tsc"}}"#,
        )
        .unwrap();
        assert_eq!(
            detect(d.path()).unwrap().0.file_name().unwrap(),
            "package.json"
        );
        std::fs::write(d.path().join("justfile"), "test:\n    cargo test\n").unwrap();
        assert_eq!(detect(d.path()).unwrap().0.file_name().unwrap(), "justfile");
        assert_eq!(kind_of(Path::new("x/Taskfile.yml")), Some(Kind::Taskfile));
        assert_eq!(kind_of(Path::new("notes.txt")), None);
    }

    #[test]
    fn init_writes_starter_import_and_respects_existing_files() {
        let d = tempfile::tempdir().unwrap();
        cmd_init(d.path(), None, false, true).unwrap();
        assert_eq!(
            std::fs::read_to_string(d.path().join("fscripts.md")).unwrap(),
            STARTER
        );
        std::fs::write(d.path().join("Makefile"), "test:\n\tcargo test\n").unwrap();
        cmd_init(d.path(), None, false, true).unwrap();
        let md = std::fs::read_to_string(d.path().join("fscripts.md")).unwrap();
        assert!(md.contains("## test") && md.contains("cargo test"), "{md}");
        cmd_init(d.path(), None, true, true).unwrap();
        assert_eq!(
            std::fs::read_to_string(d.path().join("fscripts.md")).unwrap(),
            STARTER,
            "--starter ignores importable files"
        );
        let e = cmd_init(d.path(), Some(Path::new("nope.txt")), false, true).unwrap_err();
        assert!(e.to_string().contains("don't know how to import"), "{e}");
    }
}
