//! package.json scripts ↔ fscripts.md: which scripts are missing, and adding them.

use crate::parse::Parsed;

/// Category that `fsr sync` / `fsr init` add imported scripts under.
pub const CATEGORY: &str = "package.json scripts";
/// Marks the footer `fsr init` writes, so new tasks go above it.
pub const FOOTER_MARK: &str = "<!-- fsr:footer -->";
pub const REPO_URL: &str = "https://github.com/agrublev/freedcamp-script-runner";

/// The visible footer: GitHub renders fscripts.md, so every repo links back to fsr.
pub fn footer() -> String {
    format!(
        "{FOOTER_MARK}\n\n---\n\n<sub>Run these tasks with [fsr]({REPO_URL}): `fsr` to pick one, `fsr run <task>` to run it.</sub>\n"
    )
}

/// The `package.json` script a shim writes for `name`.
pub fn shim(name: &str) -> String {
    if name
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || ":._-/@+".contains(c))
    {
        format!("fsr run {name}")
    } else {
        format!("fsr run \"{}\"", name.replace('"', "\\\""))
    }
}

/// True when `cmd` is already the shim for `name` (with or without extra args).
pub fn is_shim(name: &str, cmd: &str) -> bool {
    let s = shim(name);
    let c = cmd.trim();
    c == s || c.starts_with(&format!("{s} "))
}

/// One task block, in the same shape as `fsr generate`.
pub fn task_block(name: &str, cmd: &str) -> String {
    let fence = if cmd.contains("```") { "````" } else { "```" };
    format!("\n## {name}\n\n{cmd}\n\n{fence}bash\n{cmd}\n{fence}\n\n")
}

/// Scripts fsr can import: not shims, not empty (non-string values read as ""),
/// and with a name that stays a single `## heading`.
pub fn importable(scripts: &[(String, String)]) -> Vec<(String, String)> {
    scripts
        .iter()
        .filter(|(k, v)| {
            !v.trim().is_empty()
                && !is_shim(k, v)
                && !k.trim().is_empty()
                && !k.contains(['\n', '\r'])
                && !k.starts_with('#')
        })
        .cloned()
        .collect()
}

/// Scripts with no task of the same name. Shims are already converted.
pub fn missing(scripts: &[(String, String)], parsed: &Parsed) -> Vec<(String, String)> {
    scripts
        .iter()
        .filter(|(k, v)| !is_shim(k, v) && !parsed.all_tasks.iter().any(|t| &t.name == k))
        .cloned()
        .collect()
}

/// Shims whose task is gone from fscripts.md: `npm run <name>` would fail.
pub fn orphan_shims(scripts: &[(String, String)], parsed: &Parsed) -> Vec<String> {
    scripts
        .iter()
        .filter(|(k, v)| is_shim(k, v) && !parsed.all_tasks.iter().any(|t| &t.name == k))
        .map(|(k, _)| k.clone())
        .collect()
}

/// Name of the last `# ` heading outside code fences.
fn last_category(md: &str) -> Option<&str> {
    let mut fence = false;
    let mut last = None;
    for line in md.lines() {
        let t = line.trim_start();
        if t.starts_with("```") || t.starts_with("~~~") {
            fence = !fence;
        } else if !fence && let Some(h) = t.strip_prefix("# ") {
            last = Some(h.trim());
        }
    }
    last
}

/// `md` with `items` appended as tasks (above the footer, under [`CATEGORY`]).
pub fn append_tasks(md: &str, items: &[(String, String)]) -> String {
    if items.is_empty() {
        return md.to_string();
    }
    if md.contains("\r\n") {
        return append_tasks(&md.replace("\r\n", "\n"), items).replace('\n', "\r\n");
    }
    let (body, foot) = match md.find(FOOTER_MARK) {
        Some(i) => (&md[..i], Some(&md[i..])),
        None => (md, None),
    };
    let mut out = body.trim_end().to_string();
    if last_category(body) != Some(CATEGORY) {
        out.push_str(&format!(
            "\n\n# {CATEGORY}\n\nImported from package.json by fsr.\n"
        ));
    }
    for (k, v) in items {
        out.push_str(&task_block(k, v));
    }
    let mut out = out.trim_end().to_string();
    out.push('\n');
    if let Some(f) = foot {
        out.push('\n');
        out.push_str(f);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse::parse;
    fn s(a: &str, b: &str) -> (String, String) {
        (a.into(), b.into())
    }
    #[test]
    fn shims_quote_odd_names() {
        assert_eq!(shim("build:prod"), "fsr run build:prod");
        assert_eq!(shim("my task"), "fsr run \"my task\"");
        assert!(is_shim("dev", "fsr run dev"));
        assert!(is_shim("dev", "fsr run dev --port 3"));
        assert!(!is_shim("dev", "fsr run devx"));
        assert!(!is_shim("dev", "next dev"));
    }
    #[test]
    fn missing_skips_tasks_and_shims() {
        let p = parse("# A\n\n## build\n\n```bash\ntsc\n```\n");
        let scripts = [
            s("build", "tsc"),
            s("dev", "fsr run dev"),
            s("lint", "eslint ."),
        ];
        assert_eq!(missing(&scripts, &p), vec![s("lint", "eslint .")]);
        assert_eq!(orphan_shims(&scripts, &p), vec!["dev".to_string()]);
    }
    #[test]
    fn append_adds_category_once_and_keeps_footer_last() {
        let md = format!("# A\n\n## build\n\n```bash\ntsc\n```\n\n{}", footer());
        let once = append_tasks(&md, &[s("lint", "eslint .")]);
        let twice = append_tasks(&once, &[s("fmt", "prettier -w .")]);
        assert_eq!(twice.matches(&format!("# {CATEGORY}")).count(), 1);
        assert!(twice.trim_end().ends_with("</sub>"));
        let p = parse(&twice);
        let names: Vec<_> = p.all_tasks.iter().map(|t| t.name.as_str()).collect();
        assert_eq!(names, ["build", "lint", "fmt"]);
        assert_eq!(p.all_tasks[2].script, "prettier -w .");
        assert_eq!(p.all_tasks[2].category, CATEGORY);
    }
    #[test]
    fn footer_is_not_a_task() {
        let md = format!("# A\n\n## x\n\n```bash\necho\n```\n\n{}", footer());
        let p = parse(&md);
        assert_eq!(p.all_tasks.len(), 1);
        assert_eq!(p.all_tasks[0].script, "echo");
    }
    #[test]
    fn importable_drops_shims_empties_and_odd_names() {
        let got = importable(&[
            s("a", "echo"),
            s("b", ""),
            s("c", "fsr run c"),
            s("x\n## y", "z"),
            s("#h", "z"),
        ]);
        assert_eq!(got, vec![s("a", "echo")]);
    }
    #[test]
    fn fences_survive_backticks_and_crlf_is_kept() {
        let b = task_block("t", "echo ```");
        assert_eq!(parse(&b).all_tasks[0].script, "echo ```");
        let md = "# A\r\n\r\n## x\r\n\r\n```bash\r\necho\r\n```\r\n";
        let out = append_tasks(md, &[s("y", "ls")]);
        assert!(!out.replace("\r\n", "").contains('\n'), "all CRLF");
        assert_eq!(parse(&out).all_tasks.len(), 2);
    }
    #[test]
    fn last_category_ignores_fences() {
        assert_eq!(last_category("# A\n```\n# not\n```\n"), Some("A"));
    }
}
