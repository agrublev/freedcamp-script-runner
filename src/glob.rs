//! Small glob matcher for `sources:` / `generates:` and watch mode:
//! `*` (within one path part), `**` (any number of parts) and `?`.

use std::path::{Path, PathBuf};

/// Folders never searched or watched.
pub const SKIP_DIRS: &[&str] = &[".git", "node_modules", "target", "dist", ".fsr", ".fscr"];

fn part(pat: &[u8], text: &[u8]) -> bool {
    match (pat.first(), text.first()) {
        (None, None) => true,
        (Some(b'*'), _) => part(&pat[1..], text) || (!text.is_empty() && part(pat, &text[1..])),
        (Some(b'?'), Some(_)) => part(&pat[1..], &text[1..]),
        (Some(p), Some(t)) if p == t => part(&pat[1..], &text[1..]),
        _ => false,
    }
}

fn parts(pat: &[&str], path: &[&str]) -> bool {
    match pat.first() {
        None => path.is_empty(),
        Some(&"**") => parts(&pat[1..], path) || (!path.is_empty() && parts(pat, &path[1..])),
        Some(p) => {
            !path.is_empty()
                && part(p.as_bytes(), path[0].as_bytes())
                && parts(&pat[1..], &path[1..])
        }
    }
}

/// Does `path` (relative, `/`-separated) match `pattern`? A pattern that
/// names a folder also matches everything inside it.
pub fn matches(pattern: &str, path: &str) -> bool {
    let pat: Vec<&str> = pattern
        .trim_start_matches("./")
        .split('/')
        .filter(|p| !p.is_empty())
        .collect();
    let p: Vec<&str> = path.split('/').filter(|p| !p.is_empty()).collect();
    if parts(&pat, &p) {
        return true;
    }
    let mut dir = pat.clone();
    dir.push("**");
    parts(&dir, &p)
}

/// Files under `root` matching any pattern, as sorted relative paths.
pub fn files(root: &Path, patterns: &[String]) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = walkdir::WalkDir::new(root)
        .into_iter()
        .filter_entry(|e| {
            // A skipped folder is searched only when a pattern names it.
            let named = |n: &str| patterns.iter().any(|p| p.split('/').any(|seg| seg == n));
            e.depth() == 0
                || !matches!(e.file_name().to_str(), Some(n) if SKIP_DIRS.contains(&n) && !named(n))
        })
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_file())
        .filter_map(|e| {
            let rel = e.path().strip_prefix(root).ok()?.to_path_buf();
            let text = rel.to_string_lossy().replace('\\', "/");
            patterns.iter().any(|p| matches(p, &text)).then_some(rel)
        })
        .collect();
    out.sort();
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn glob_rules() {
        assert!(matches("src/**/*.rs", "src/main.rs"));
        assert!(matches("src/**/*.rs", "src/a/b/c.rs"));
        assert!(!matches("src/**/*.rs", "tests/a.rs"));
        assert!(matches("*.md", "Readme.md"));
        assert!(!matches("*.md", "docs/a.md"));
        assert!(matches("**/*.md", "docs/a.md"));
        assert!(matches("Cargo.toml", "Cargo.toml"));
        assert!(matches("src", "src/a/b.rs"), "a folder matches its files");
        assert!(matches("./src/", "src/a.rs"));
        assert!(matches("a?c.txt", "abc.txt"));
        assert!(!matches("a?c.txt", "ac.txt"));
        assert!(matches("**", "any/thing"));
    }
    #[test]
    fn finds_files_and_skips_build_folders() {
        let d = tempfile::tempdir().unwrap();
        for f in ["src/a.rs", "src/x/b.rs", "node_modules/p/c.rs", "Readme.md"] {
            let p = d.path().join(f);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, "").unwrap();
        }
        assert_eq!(
            files(d.path(), &["**/*.rs".into()]),
            [PathBuf::from("src/a.rs"), PathBuf::from("src/x/b.rs")]
        );
        assert_eq!(
            files(d.path(), &["*.md".into()]),
            [PathBuf::from("Readme.md")]
        );
        assert_eq!(
            files(d.path(), &["node_modules/**/*.rs".into()]),
            [PathBuf::from("node_modules/p/c.rs")],
            "a named build folder is searched"
        );
    }
}
