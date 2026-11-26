//! The quick summary of fscripts.md that agents show when a session opens:
//! task groups with their tasks, then the `# Agent Guide` rules.

use super::guide::Guide;
use crate::parse::{AGENT_GUIDE, Parsed};
use unicode_width::UnicodeWidthStr;

const MAX_GROUPS: usize = 12;
const MAX_TASKS: usize = 8;

fn pad(s: &str, width: usize) -> String {
    format!("{s}{}", " ".repeat(width.saturating_sub(s.width())))
}

/// Aligned `  label  text` rows.
fn rows(pairs: &[(String, String)]) -> Vec<String> {
    let w = pairs.iter().map(|(l, _)| l.width()).max().unwrap_or(0);
    pairs
        .iter()
        .map(|(l, t)| format!("  {}  {t}", pad(l, w)).trim_end().to_string())
        .collect()
}

fn task_line(names: &[&str]) -> String {
    let shown = names[..names.len().min(MAX_TASKS)].join(" · ");
    match names.len().saturating_sub(MAX_TASKS) {
        0 => shown,
        more => format!("{shown} · +{more} more"),
    }
}

/// Plain-text summary (no colors: it is also a hook's `systemMessage`).
pub fn text(parsed: &Parsed, guide: Option<&Guide>) -> String {
    let groups: Vec<(String, Vec<&str>)> = parsed
        .categories
        .iter()
        .filter(|c| !c.tasks.is_empty())
        .map(|c| {
            let label = if c.name.is_empty() { "Tasks" } else { &c.name };
            (
                label.to_string(),
                c.tasks.iter().map(|t| t.name.as_str()).collect(),
            )
        })
        .collect();
    let total: usize = groups.iter().map(|g| g.1.len()).sum();
    let mut out = vec![if total == 0 {
        "fscripts.md · no tasks yet".to_string()
    } else {
        format!(
            "fscripts.md · {total} task{} · run one with `fsr run <task>`",
            if total == 1 { "" } else { "s" }
        )
    }];
    let pairs: Vec<(String, String)> = groups
        .iter()
        .take(MAX_GROUPS)
        .map(|(l, names)| (l.clone(), task_line(names)))
        .collect();
    out.extend(rows(&pairs));
    if groups.len() > MAX_GROUPS {
        out.push(format!("  +{} more groups", groups.len() - MAX_GROUPS));
    }
    match guide {
        Some(g) if !g.rules.is_empty() => {
            out.push(AGENT_GUIDE.to_string());
            let pairs: Vec<(String, String)> = g
                .rules
                .iter()
                .map(|r| (r.title.clone(), r.digest.clone()))
                .collect();
            out.extend(rows(&pairs));
        }
        Some(g) => out.push(format!("{AGENT_GUIDE}: {}", g.intro).trim_end().to_string()),
        None => out.push(format!(
            "No `# {AGENT_GUIDE}` section yet: run `fsr agents install` to add commit, branch and PR rules."
        )),
    }
    out.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agents::guide::find;
    use crate::parse::parse;

    const MD: &str = "# Agent Guide\n\nRules.\n\n## Commits\n\nConventional.\n\n## Pull requests\n\nAlways.\n\n# Build\n\n## build\n\n```bash\nmake\n```\n\n## watch\n\n```bash\nmake -w\n```\n\n# 🚀 Release\n\n## release\n\n```bash\n./r\n```\n";

    #[test]
    fn lists_groups_then_rules() {
        let s = text(&parse(MD), find(MD).as_ref());
        assert_eq!(
            s,
            "fscripts.md · 3 tasks · run one with `fsr run <task>`\n  Build       build · watch\n  🚀 Release  release\nAgent Guide\n  Commits        Conventional.\n  Pull requests  Always."
        );
    }

    #[test]
    fn caps_long_lists_and_handles_missing_parts() {
        let mut md = String::from("## root\n\n```bash\nx\n```\n\n# Many\n\n");
        for i in 0..10 {
            md.push_str(&format!("## t{i}\n\n```bash\nx\n```\n\n"));
        }
        let s = text(&parse(&md), None);
        assert!(s.starts_with("fscripts.md · 11 tasks"), "{s}");
        assert!(s.contains("  Tasks  root\n"), "{s}");
        assert!(s.contains("t7 · +2 more"), "{s}");
        assert!(s.ends_with("run `fsr agents install` to add commit, branch and PR rules."));
        let empty = text(&parse(""), find("# Agent Guide\n\nJust prose.\n").as_ref());
        assert_eq!(
            empty,
            "fscripts.md · no tasks yet\nAgent Guide: Just prose."
        );
    }
}
