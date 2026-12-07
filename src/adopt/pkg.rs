//! Editing package.json (shims, devDependency) and the README badge, keeping
//! key order and indentation.

use super::sync::{is_shim, shim};
use anyhow::{Context, Result};
use serde_json::Value;
use std::path::Path;

/// npm runs these on install/publish: a shim would break machines without fsr.
const LIFECYCLE: &[&str] = &[
    "install",
    "preinstall",
    "postinstall",
    "prepare",
    "preprepare",
    "postprepare",
    "prepublish",
    "prepublishOnly",
    "publish",
    "postpublish",
    "prepack",
    "postpack",
    "preversion",
    "version",
    "postversion",
    "dependencies",
];

pub const BADGE: &str = "[![tasks: fscripts.md](https://img.shields.io/badge/tasks-fscripts.md-6c5ce7)](https://github.com/agrublev/freedcamp-script-runner)";

/// Lifecycle scripts, and `pre<x>`/`post<x>` hooks of an existing script `x`.
pub fn is_lifecycle(name: &str, names: &[&str]) -> bool {
    LIFECYCLE.contains(&name)
        || ["pre", "post"].iter().any(|p| {
            name.strip_prefix(p)
                .is_some_and(|base| !base.is_empty() && names.contains(&base))
        })
}

/// True when `body` runs the package.json script `name` (a shim would loop).
pub fn calls_script(body: &str, name: &str) -> bool {
    let mut calls = vec![
        format!("npm run {name}"),
        format!("npm run-script {name}"),
        format!("yarn {name}"),
        format!("yarn run {name}"),
        format!("pnpm {name}"),
        format!("pnpm run {name}"),
        format!("bun run {name}"),
    ];
    if ["start", "test", "stop", "restart"].contains(&name) {
        calls.push(format!("npm {name}"));
        calls.push(format!("bun {name}"));
    }
    body.lines().any(|line| {
        let words: Vec<&str> = line.split_whitespace().collect();
        let joined = format!(" {} ", words.join(" "));
        calls.iter().any(|c| joined.contains(&format!(" {c} ")))
    })
}

/// Leading whitespace of the first indented line (npm keeps the file's indent).
pub fn detect_indent(text: &str) -> String {
    text.lines()
        .find_map(|l| {
            let ws: String = l.chars().take_while(|c| *c == ' ' || *c == '\t').collect();
            (!ws.is_empty() && ws.len() < l.len()).then_some(ws)
        })
        .unwrap_or_else(|| "  ".into())
}

/// Serialize like the original file: same indent, trailing newline if it had one.
pub fn to_text(v: &Value, indent: &str, newline: bool) -> Result<String> {
    use serde::Serialize;
    let mut buf = Vec::new();
    let fmt = serde_json::ser::PrettyFormatter::with_indent(indent.as_bytes());
    let mut ser = serde_json::Serializer::with_formatter(&mut buf, fmt);
    v.serialize(&mut ser)?;
    let mut s = String::from_utf8(buf)?;
    if newline {
        s.push('\n');
    }
    Ok(s)
}

/// What [`shim_scripts`] did.
#[derive(Debug, Default, PartialEq)]
pub struct ShimReport {
    pub shimmed: Vec<String>,
    /// (name, reason) kept as they were.
    pub skipped: Vec<(String, String)>,
}

/// Point every eligible script at `fsr run <name>`. `task_body` returns the
/// fscripts.md script for a name (None = no such task, so no shim).
pub fn shim_scripts(pkg: &mut Value, task_body: &dyn Fn(&str) -> Option<String>) -> ShimReport {
    let mut r = ShimReport::default();
    let Some(map) = pkg.get_mut("scripts").and_then(Value::as_object_mut) else {
        return r;
    };
    let names: Vec<String> = map.keys().cloned().collect();
    let refs: Vec<&str> = names.iter().map(String::as_str).collect();
    for name in &names {
        let skip = |why: &str| (name.clone(), why.to_string());
        let Some(cmd) = map[name].as_str().map(str::to_string) else {
            r.skipped.push(skip("not a string"));
            continue;
        };
        if is_shim(name, &cmd) {
            continue;
        }
        if is_lifecycle(name, &refs) {
            r.skipped.push(skip("npm lifecycle script"));
            continue;
        }
        match task_body(name) {
            None => r.skipped.push(skip("no task in fscripts.md")),
            Some(b) if calls_script(&b, name) => r
                .skipped
                .push(skip("its task runs this script (would loop)")),
            Some(b) if b.trim() != cmd.trim() => r
                .skipped
                .push(skip("its fscripts.md task runs something else")),
            Some(_) => {
                map.insert(name.clone(), Value::String(shim(name)));
                r.shimmed.push(name.clone());
            }
        }
    }
    r
}

/// Add `fscr` to devDependencies (so `npx`/shims work for every teammate).
pub fn add_dev_dep(pkg: &mut Value, version: &str) -> bool {
    let has = |k: &str| pkg.get(k).and_then(|d| d.get("fscr")).is_some();
    if has("devDependencies") || has("dependencies") {
        return false;
    }
    let Some(obj) = pkg.as_object_mut() else {
        return false;
    };
    let dev = obj
        .entry("devDependencies")
        .or_insert_with(|| Value::Object(Default::default()));
    match dev.as_object_mut() {
        Some(d) => {
            d.insert("fscr".into(), Value::String(format!("^{version}")));
            true
        }
        None => false,
    }
}

/// Rewrite package.json in place with `edit`; returns what `edit` returned.
pub fn edit_package_json<T>(path: &Path, edit: impl FnOnce(&mut Value) -> T) -> Result<T> {
    let text =
        std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
    let mut v: Value =
        serde_json::from_str(&text).with_context(|| format!("parsing {}", path.display()))?;
    let out = edit(&mut v);
    let mut next = to_text(&v, &detect_indent(&text), text.ends_with('\n'))?;
    if text.contains("\r\n") {
        next = next.replace('\n', "\r\n");
    }
    if next != text {
        crate::fsutil::write_atomic(path, next.as_bytes())?;
    }
    Ok(out)
}

/// README text with the badge under the first `# ` title (or on top). None if present.
pub fn with_badge(readme: &str) -> Option<String> {
    if readme.contains("badge/tasks-fscripts.md") {
        return None;
    }
    let mut lines: Vec<&str> = readme.lines().collect();
    let at = match lines.first() {
        Some(l) if l.starts_with("# ") => 1,
        _ => 0,
    };
    let block = if at == 1 { ["", BADGE] } else { [BADGE, ""] };
    for (i, l) in block.iter().enumerate() {
        lines.insert(at + i, l);
    }
    let eol = if readme.contains("\r\n") {
        "\r\n"
    } else {
        "\n"
    };
    let mut s = lines.join(eol);
    if readme.ends_with('\n') || readme.is_empty() {
        s.push_str(eol);
    }
    Some(s)
}

/// The project's README file, if any.
pub fn find_readme(dir: &Path) -> Option<std::path::PathBuf> {
    ["README.md", "Readme.md", "readme.md"]
        .iter()
        .map(|n| dir.join(n))
        .find(|p| p.is_file())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn lifecycle_rules() {
        let names = ["test", "pretest", "prettier", "postbuild"];
        assert!(is_lifecycle("prepare", &names));
        assert!(is_lifecycle("pretest", &names));
        assert!(!is_lifecycle("prettier", &names), "not a hook of 'ttier'");
        assert!(!is_lifecycle("postbuild", &names), "no 'build' script");
        assert!(!is_lifecycle("test", &names));
    }
    #[test]
    fn loop_detection() {
        assert!(calls_script("yarn dev", "dev"));
        assert!(calls_script("cd x && npm run dev -- --x", "dev"));
        assert!(calls_script("npm test", "test"));
        assert!(!calls_script("yarn dev:web", "dev"));
        assert!(!calls_script("next dev", "dev"));
    }
    #[test]
    fn shims_keep_order_and_skip_unsafe() {
        let mut pkg = json!({"name":"x","scripts":{
            "dev":"next dev","prepare":"husky","loop":"yarn loop","gone":"y","ok":"fsr run ok"}});
        let r = shim_scripts(&mut pkg, &|n| match n {
            "dev" => Some("next dev".into()),
            "loop" => Some("yarn loop".into()),
            "gone" => Some("something else".into()),
            "prepare" => Some("husky".into()),
            _ => None,
        });
        assert_eq!(r.shimmed, ["dev"]);
        assert_eq!(r.skipped.len(), 3);
        assert!(
            r.skipped
                .iter()
                .any(|(n, why)| n == "gone" && why.contains("something else"))
        );
        let keys: Vec<_> = pkg["scripts"]
            .as_object()
            .unwrap()
            .keys()
            .cloned()
            .collect();
        assert_eq!(keys, ["dev", "prepare", "loop", "gone", "ok"]);
        assert_eq!(pkg["scripts"]["dev"], "fsr run dev");
        assert_eq!(pkg["scripts"]["prepare"], "husky");
    }
    #[test]
    fn package_json_roundtrip_keeps_indent_and_order() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("package.json");
        std::fs::write(&p, "{\n    \"z\": 1,\n    \"a\": {\"b\": 2}\n}\n").unwrap();
        edit_package_json(&p, |v| add_dev_dep(v, "7.8.0")).unwrap();
        let s = std::fs::read_to_string(&p).unwrap();
        assert!(s.starts_with("{\n    \"z\": 1,\n    \"a\""));
        assert!(s.contains("\"fscr\": \"^7.8.0\""));
        assert!(s.ends_with("}\n"));
        assert!(!edit_package_json(&p, |v| add_dev_dep(v, "7.8.0")).unwrap());
    }
    #[test]
    fn non_string_scripts_and_crlf_are_kept() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("package.json");
        std::fs::write(
            &p,
            "{\r\n  \"scripts\": {\r\n    \"a\": \"x\",\r\n    \"b\": 5\r\n  }\r\n}\r\n",
        )
        .unwrap();
        let r = edit_package_json(&p, |v| shim_scripts(v, &|_| Some("x".into()))).unwrap();
        assert_eq!(r.shimmed, ["a"]);
        let s = std::fs::read_to_string(&p).unwrap();
        assert!(
            s.contains("\"b\": 5") && !s.replace("\r\n", "").contains('\n'),
            "{s:?}"
        );
        assert!(with_badge("# T\r\nhi\r\n").unwrap().ends_with("hi\r\n"));
    }
    #[test]
    fn tab_indent_detected() {
        assert_eq!(detect_indent("{\n\t\"a\": 1\n}"), "\t");
    }
    #[test]
    fn badge_goes_under_title_once() {
        let r = with_badge("# App\n\nHello\n").unwrap();
        assert_eq!(r, format!("# App\n\n{BADGE}\n\nHello\n"));
        assert!(with_badge(&r).is_none());
        assert!(with_badge("Hello\n").unwrap().starts_with(BADGE));
    }
}
