//! Makefile → tasks. Phony-style targets become tasks. A recipe that uses
//! make's own variables or functions can't be copied as shell, so that task
//! calls `make <target>` instead and the Makefile keeps doing the work.

use super::{Imported, ImportedTask};

fn target_name(s: &str) -> bool {
    !s.is_empty()
        && !s.starts_with('.')
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || "_-.:".contains(c))
}

/// Looks like a file make builds (`app.o`, `build/app`), not a task name.
fn file_like(s: &str) -> bool {
    s.contains('/') || s.rsplit_once('.').is_some_and(|(_, ext)| !ext.is_empty())
}

/// True when the line needs make to expand it.
fn needs_make(line: &str) -> bool {
    ["$(", "${", "$@", "$<", "$^", "$?", "$*", "$$"]
        .iter()
        .any(|m| line.contains(m))
}

struct Rule {
    name: String,
    deps: Vec<String>,
    doc: String,
    recipe: Vec<String>,
}

fn rules(text: &str) -> (Vec<Rule>, Vec<String>) {
    let mut rules: Vec<Rule> = Vec::new();
    let mut phony: Vec<String> = Vec::new();
    let mut doc: Vec<String> = Vec::new();
    let mut open: Vec<usize> = Vec::new();
    for line in text.lines() {
        if let Some(cmd) = line.strip_prefix('\t') {
            for &i in &open {
                rules[i].recipe.push(cmd.to_string());
            }
            continue;
        }
        let t = line.trim();
        if t.is_empty() {
            doc.clear();
            open.clear();
            continue;
        }
        if let Some(c) = t.strip_prefix('#') {
            doc.push(c.trim_start_matches('#').trim().to_string());
            continue;
        }
        open.clear();
        if let Some(list) = t.strip_prefix(".PHONY:") {
            phony.extend(list.split_whitespace().map(str::to_string));
            doc.clear();
            continue;
        }
        let Some(colon) = t.find(':') else {
            doc.clear();
            continue;
        };
        // `VAR := x`, `VAR ::= x`, `target: VAR = x` and `VAR = a:b` are not rules.
        let after = &t[colon + 1..];
        if after.starts_with('=') || after.starts_with(":=") || t[..colon].contains('=') {
            doc.clear();
            continue;
        }
        let (deps, inline_doc) = match after.split_once("##") {
            Some((d, c)) => (d, c.trim()),
            None => (after.split('#').next().unwrap_or(""), ""),
        };
        if deps.contains('=') {
            doc.clear();
            continue;
        }
        let deps: Vec<String> = deps.split_whitespace().map(str::to_string).collect();
        for name in t[..colon].split_whitespace() {
            if !target_name(name) || name.contains('%') {
                continue;
            }
            open.push(rules.len());
            rules.push(Rule {
                name: name.to_string(),
                deps: deps.clone(),
                doc: if inline_doc.is_empty() {
                    doc.join(" ")
                } else {
                    inline_doc.to_string()
                },
                recipe: Vec::new(),
            });
        }
        doc.clear();
    }
    (rules, phony)
}

pub fn import(text: &str) -> Imported {
    let (rules, phony) = rules(text);
    let mut out = Imported::default();
    let is_task = |r: &Rule| phony.contains(&r.name) || !file_like(&r.name);
    let task_names: Vec<&str> = rules
        .iter()
        .filter(|r| is_task(r))
        .map(|r| r.name.as_str())
        .collect();
    let mut wrapped = 0;
    for r in rules.iter().filter(|r| is_task(r)) {
        if out
            .groups
            .iter()
            .any(|(_, t)| t.iter().any(|t| t.name == r.name))
        {
            continue;
        }
        // Dependencies on files, or a recipe written in make's language,
        // stay with make.
        let plain_deps = r.deps.iter().all(|d| task_names.contains(&d.as_str()));
        let plain = plain_deps && !r.recipe.iter().any(|l| needs_make(l));
        let task = if plain && !(r.recipe.is_empty() && r.deps.is_empty()) {
            let lines: Vec<String> = r
                .recipe
                .iter()
                .map(|l| {
                    let quiet = l.strip_prefix('@').unwrap_or(l);
                    match quiet.strip_prefix('-') {
                        Some(cmd) if !cmd.starts_with('-') => {
                            format!(
                                "{} || true",
                                cmd.strip_prefix('@').unwrap_or(cmd).trim_start()
                            )
                        }
                        _ => quiet.to_string(),
                    }
                })
                .collect();
            ImportedTask {
                name: r.name.clone(),
                description: r.doc.clone(),
                requires: r.deps.clone(),
                lang: "bash".into(),
                script: if lines.is_empty() {
                    format!("echo \"{}: done\"", r.name)
                } else {
                    lines.join("\n")
                },
                ..Default::default()
            }
        } else {
            wrapped += 1;
            ImportedTask {
                name: r.name.clone(),
                description: r.doc.clone(),
                lang: "bash".into(),
                script: format!("make {}", r.name),
                ..Default::default()
            }
        };
        out.push("Tasks", task);
    }
    if wrapped > 0 {
        out.notes.push(format!(
            "{wrapped} task(s) call `make <target>` because their recipes use make variables or build files; keep the Makefile"
        ));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const MAKEFILE: &str = "CC := gcc\nOUT = build\n\n.PHONY: all test clean lint\n\n# Build everything\nall: test lint\n\ntest: ## Run the tests\n\t@cargo test\n\t-rm -f junk\n\nlint:\n\tcargo clippy\n\nclean:\n\trm -rf $(OUT)\n\nbuild/app: main.c\n\t$(CC) -o $@ $<\n\n%.o: %.c\n\t$(CC) -c $<\n\nrelease: build/app\n\t./ship.sh\n";

    #[test]
    fn phony_targets_become_tasks() {
        let i = import(MAKEFILE);
        let tasks = &i.groups[0].1;
        let names: Vec<&str> = tasks.iter().map(|t| t.name.as_str()).collect();
        assert_eq!(names, ["all", "test", "lint", "clean", "release"]);
        assert_eq!(tasks[0].description, "Build everything");
        assert_eq!(tasks[0].requires, ["test", "lint"]);
        assert_eq!(tasks[0].script, "echo \"all: done\"");
        assert_eq!(tasks[1].description, "Run the tests");
        assert_eq!(tasks[1].script, "cargo test\nrm -f junk || true");
        assert_eq!(
            tasks[3].script, "make clean",
            "make variables stay with make"
        );
        assert_eq!(
            tasks[4].script, "make release",
            "file prerequisites stay with make"
        );
        assert!(tasks[4].requires.is_empty());
        assert!(
            i.notes[0].starts_with("2 task(s) call `make <target>`"),
            "{:?}",
            i.notes
        );
    }

    #[test]
    fn variables_and_pattern_rules_are_not_tasks() {
        let i = import("A = 1\nB := x:y\n%.o: %.c\n\tcc $<\n");
        assert_eq!(i.task_count(), 0);
    }
}
