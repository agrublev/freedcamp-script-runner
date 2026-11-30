//! `sources:` / `generates:`: skip a task whose inputs did not change.
//!
//! With `generates:`, the task is fresh when every output exists and none is
//! older than the newest source. With `sources:` alone, fsr remembers the
//! sources' paths, sizes and modification times from the last successful run
//! (in `~/.fsr/sources.json`).

use crate::project::Unit;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

fn store() -> PathBuf {
    crate::cache::default_dir().join("sources.json")
}

fn key(u: &Unit) -> String {
    crate::hash::hash16(&format!(
        "{}\n{}\n{}",
        u.project.root.display(),
        u.task.name,
        u.task.env.as_deref().unwrap_or("")
    ))
}

fn mtime(p: &Path) -> Option<SystemTime> {
    std::fs::metadata(p).and_then(|m| m.modified()).ok()
}

/// Paths, sizes and modification times of the files matching `patterns`.
pub fn fingerprint(root: &Path, patterns: &[String]) -> String {
    let mut text = String::new();
    for f in crate::glob::files(root, patterns) {
        let meta = std::fs::metadata(root.join(&f)).ok();
        let nanos = meta
            .as_ref()
            .and_then(|m| m.modified().ok())
            .and_then(|t| t.duration_since(SystemTime::UNIX_EPOCH).ok())
            .map_or(0, |d| d.as_nanos());
        let size = meta.map_or(0, |m| m.len());
        text.push_str(&format!("{}\t{size}\t{nanos}\n", f.display()));
    }
    crate::hash::hash16(&text)
}

/// The folder a task's globs are relative to: its `dir:`, else its
/// fscripts.md folder.
pub fn base(u: &Unit) -> PathBuf {
    match &u.task.dir {
        Some(d) => u.project.root.join(d),
        None => u.project.root.clone(),
    }
}

/// True when the task declares `sources:` and nothing changed since it last
/// succeeded. Tasks without `sources:` always run.
pub fn is_fresh(u: &Unit) -> bool {
    let t = &u.task;
    if t.sources.is_empty() {
        return false;
    }
    let root = base(u);
    let sources = crate::glob::files(&root, &t.sources);
    if !t.generates.is_empty() {
        let newest = sources.iter().filter_map(|f| mtime(&root.join(f))).max();
        // Every `generates` entry must match a file.
        let outputs: Option<Vec<SystemTime>> = t
            .generates
            .iter()
            .map(|g| {
                crate::glob::files(&root, std::slice::from_ref(g))
                    .iter()
                    .filter_map(|f| mtime(&root.join(f)))
                    .min()
            })
            .collect();
        return match (outputs.and_then(|o| o.into_iter().min()), newest) {
            (Some(oldest_output), Some(newest_source)) => oldest_output >= newest_source,
            (Some(_), None) => true,
            _ => false,
        };
    }
    let saved = crate::fsutil::read_json(&store()).ok();
    saved.is_some_and(|s| s[key(u)] == fingerprint(&root, &t.sources).as_str())
}

/// Remember the sources of a task that just succeeded.
pub fn record(u: &Unit) {
    let t = &u.task;
    if t.sources.is_empty() || !t.generates.is_empty() {
        return;
    }
    let path = store();
    let mut all = crate::fsutil::read_json(&path).unwrap_or_else(|_| serde_json::json!({}));
    if !all.is_object() {
        all = serde_json::json!({});
    }
    all[key(u)] = fingerprint(&base(u), &t.sources).into();
    let _ = crate::fsutil::write_json(&path, &all);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse::Task;
    use crate::project::Project;
    use std::rc::Rc;

    fn unit(root: &Path, sources: &[&str], generates: &[&str]) -> Unit {
        Unit {
            task: Task {
                name: "build".into(),
                sources: sources.iter().map(|s| s.to_string()).collect(),
                generates: generates.iter().map(|s| s.to_string()).collect(),
                ..Default::default()
            },
            project: Rc::new(Project {
                root: root.to_path_buf(),
                ..Default::default()
            }),
            args: Vec::new(),
        }
    }

    fn touch(p: &Path, secs_ago: u64) {
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        let f = std::fs::File::create(p).unwrap();
        f.set_modified(SystemTime::now() - std::time::Duration::from_secs(secs_ago))
            .unwrap();
    }

    #[test]
    fn outputs_newer_than_sources_are_fresh() {
        let d = tempfile::tempdir().unwrap();
        touch(&d.path().join("src/a.rs"), 100);
        let u = unit(d.path(), &["src/**/*.rs"], &["out/bin"]);
        assert!(!is_fresh(&u), "no output yet");
        touch(&d.path().join("out/bin"), 50);
        assert!(is_fresh(&u));
        touch(&d.path().join("src/b.rs"), 10);
        assert!(!is_fresh(&u), "a source is newer than the output");
    }

    #[test]
    fn tasks_without_sources_always_run() {
        let d = tempfile::tempdir().unwrap();
        assert!(!is_fresh(&unit(d.path(), &[], &[])));
        assert!(!is_fresh(&unit(d.path(), &[], &["out"])));
    }

    #[test]
    fn fingerprint_changes_with_files() {
        let d = tempfile::tempdir().unwrap();
        touch(&d.path().join("a.txt"), 100);
        let pats = vec!["*.txt".to_string()];
        let one = fingerprint(d.path(), &pats);
        assert_eq!(one, fingerprint(d.path(), &pats));
        touch(&d.path().join("b.txt"), 100);
        let two = fingerprint(d.path(), &pats);
        assert_ne!(one, two);
        touch(&d.path().join("a.txt"), 5);
        assert_ne!(two, fingerprint(d.path(), &pats));
    }
}
