//! `fsr list --json`: tasks with the line of their `## heading`, for editors,
//! CI and `fsr mcp`.

use crate::parse::Task;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::path::Path;

/// 1-based line of each task's heading, in task order (duplicates in order).
pub fn heading_lines(md: &str, tasks: &[Task]) -> Vec<Option<usize>> {
    let mut fence = false;
    let mut heads: Vec<(usize, String)> = Vec::new();
    for (i, line) in md.lines().enumerate() {
        let t = line.trim_start();
        if t.starts_with("```") || t.starts_with("~~~") {
            fence = !fence;
        } else if !fence && let Some(h) = t.strip_prefix("## ") {
            heads.push((i + 1, h.trim().trim_end_matches('#').trim().to_string()));
        }
    }
    let mut cursor: HashMap<&str, usize> = HashMap::new();
    tasks
        .iter()
        .map(|t| {
            let from = cursor.get(t.name.as_str()).copied().unwrap_or(0);
            let hit = heads[from..].iter().position(|(_, h)| h == &t.name)?;
            cursor.insert(&t.name, from + hit + 1);
            Some(heads[from + hit].0)
        })
        .collect()
}

/// The JSON document `fsr list --json` prints.
pub fn tasks_json(file: &Path, md: &str, tasks: &[Task]) -> Value {
    let lines = heading_lines(md, tasks);
    let items: Vec<Value> = tasks
        .iter()
        .zip(lines)
        .map(|(t, line)| {
            json!({
                "name": t.name,
                "description": t.description,
                "category": t.category,
                "script": t.script,
                "lang": t.lang,
                "env": t.env,
                "line": line,
            })
        })
        .collect();
    json!({"file": file.display().to_string(), "tasks": items})
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse::parse;
    #[test]
    fn lines_skip_fences_and_follow_duplicates() {
        let md = "# A\n\n## build\n\n```bash\n## build\n```\n\n## [env:prod]\n\n## build\n\n```bash\nx\n```\n";
        let p = parse(md);
        assert_eq!(heading_lines(md, &p.all_tasks), [Some(3), Some(11)]);
        let v = tasks_json(Path::new("/x/fscripts.md"), md, &p.all_tasks);
        assert_eq!(v["tasks"][1]["env"], "prod");
        assert_eq!(v["tasks"][1]["line"], 11);
        assert_eq!(v["file"], "/x/fscripts.md");
    }
}
