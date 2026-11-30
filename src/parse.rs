//! Port of `lib/parsers/parse.js` and `lib/parsers/parseScriptsMd.js`.
//!
//! `#` headings are categories, `##` headings are tasks. The paragraph and the
//! code block following a task heading become its description and script.
//! `## [env:name]` starts an environment profile section within a category.
//! `# Agent Guide` is reserved for AI-agent rules (see `crate::agents`): it is
//! neither a category nor a source of tasks.
//!
//! Beyond the JS parser: lowercase `key: value` lines under a task heading
//! (`requires:`, `dir:`, `env:`, `args:`, `sources:`, `generates:`) are task
//! settings, not description; words after the fence language (` ```bash
//! pipefail`) are flags; and an ` ```env ` block above the first heading
//! holds file-wide variables.

use pulldown_cmark::{CodeBlockKind, Event, HeadingLevel, Parser, Tag, TagEnd};
use std::path::Path;

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Task {
    pub name: String,
    pub description: String,
    pub script: String,
    pub lang: Option<String>,
    pub order: usize,
    pub env: Option<String>,
    pub category: String,
    /// `requires: a, b`: tasks that run first.
    pub requires: Vec<String>,
    /// `dir: path`: working folder, relative to the folder of fscripts.md.
    pub dir: Option<String>,
    /// `env: KEY=value …`: variables for this task.
    pub vars: Vec<(String, String)>,
    /// `args: name, other=default`: named arguments.
    pub args: Vec<ArgSpec>,
    /// `sources: glob, …`: inputs; with them an up-to-date task is skipped.
    pub sources: Vec<String>,
    /// `generates: glob, …`: outputs compared with `sources`.
    pub generates: Vec<String>,
    /// Words after the fence language (` ```bash pipefail`).
    pub flags: Vec<String>,
    /// 1-based line in the file where the script starts (0 = unknown).
    pub line: usize,
}

/// A named argument declared with `args:`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ArgSpec {
    pub name: String,
    /// `None` = required.
    pub default: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Category {
    pub name: String,
    pub description: String,
    /// Insertion-ordered (name, task); same name → last definition wins (as in JS).
    pub tasks: Vec<Task>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Parsed {
    pub categories: Vec<Category>,
    pub all_tasks: Vec<Task>,
    /// Variables from an ` ```env ` block above the first heading.
    pub vars: Vec<(String, String)>,
}

#[derive(Debug, Clone, PartialEq)]
enum Block {
    Heading(u8, String),
    Paragraph(String),
    /// Fence info string, code, 1-based line of the first code line.
    Code(Option<String>, String, usize),
    Other,
}

fn level(l: HeadingLevel) -> u8 {
    l as u8
}

/// Top-level blocks, mirroring `marked.lexer(...).filter(t => t.type !== "space")`.
fn blocks(md: &str) -> Vec<Block> {
    let mut out = Vec::new();
    let mut depth = 0usize;
    let mut code: Option<(Option<String>, String, usize)> = None;
    for (ev, range) in Parser::new(md).into_offset_iter() {
        match ev {
            Event::Start(tag) => {
                if depth == 0 {
                    match &tag {
                        Tag::Heading { level: l, .. } => {
                            let raw = &md[range.clone()];
                            out.push(Block::Heading(level(*l), heading_text(raw)));
                        }
                        Tag::Paragraph => {
                            out.push(Block::Paragraph(paragraph_raw(md, range.clone())))
                        }
                        Tag::CodeBlock(kind) => {
                            let lang = match kind {
                                CodeBlockKind::Fenced(info) => {
                                    let t = info.trim();
                                    (!t.is_empty()).then(|| t.to_string())
                                }
                                CodeBlockKind::Indented => None,
                            };
                            let fence = md[..range.start].matches('\n').count() + 1;
                            let first = match kind {
                                CodeBlockKind::Fenced(_) => fence + 1,
                                CodeBlockKind::Indented => fence,
                            };
                            code = Some((lang, String::new(), first));
                        }
                        _ => out.push(Block::Other),
                    }
                }
                depth += 1;
            }
            Event::End(end) => {
                depth -= 1;
                if depth == 0
                    && matches!(end, TagEnd::CodeBlock)
                    && let Some((lang, mut text, line)) = code.take()
                {
                    if text.ends_with('\n') {
                        text.pop();
                    }
                    out.push(Block::Code(lang, text, line));
                }
            }
            Event::Text(t) if depth == 1 => {
                if let Some((_, buf, _)) = code.as_mut() {
                    buf.push_str(&t);
                }
            }
            Event::Html(_) | Event::Rule if depth == 0 => out.push(Block::Other),
            _ => {}
        }
    }
    out
}

/// marked keeps leading indentation and drops the trailing newline.
fn paragraph_raw(md: &str, r: std::ops::Range<usize>) -> String {
    let line_start = md[..r.start].rfind('\n').map_or(0, |i| i + 1);
    let start = if md[line_start..r.start]
        .chars()
        .all(|c| c == ' ' || c == '\t')
    {
        line_start
    } else {
        r.start
    };
    md[start..r.end].trim_end_matches(['\n', '\r']).to_string()
}

pub(crate) fn heading_text(raw: &str) -> String {
    let line = raw.lines().next().unwrap_or("").trim();
    let line = line.trim_start_matches('#').trim();
    // strip optional closing #'s (ATX)
    let stripped = line.trim_end_matches('#');
    if stripped.len() != line.len() && (stripped.is_empty() || stripped.ends_with(' ')) {
        stripped.trim().to_string()
    } else {
        line.to_string()
    }
}

/// Title of the reserved section that holds rules for AI coding agents.
pub const AGENT_GUIDE: &str = "Agent Guide";

/// True for an `Agent Guide` heading: case-insensitive, emoji and punctuation
/// ignored (`# 🤖 Agent Guide` counts).
pub fn is_agent_guide(heading: &str) -> bool {
    let words: Vec<String> = heading
        .split_whitespace()
        .map(|w| w.chars().filter(|c| c.is_alphanumeric()).collect())
        .filter(|w: &String| !w.is_empty())
        .collect();
    words.join(" ").eq_ignore_ascii_case(AGENT_GUIDE)
}

fn env_section(text: &str) -> Option<&str> {
    text.strip_prefix("[env:")?
        .strip_suffix(']')
        .filter(|n| !n.is_empty() && !n.contains(']'))
}

fn set_var(vars: &mut Vec<(String, String)>, k: &str, v: &str) {
    match vars.iter_mut().find(|(ek, _)| ek == k) {
        Some(e) => e.1 = v.into(),
        None => vars.push((k.into(), v.into())),
    }
}

pub fn is_ident(s: &str) -> bool {
    let mut c = s.chars();
    c.next()
        .is_some_and(|f| f.is_ascii_alphabetic() || f == '_')
        && c.all(|x| x.is_ascii_alphanumeric() || x == '_')
}

fn unquote(v: &str) -> &str {
    let v = v.trim();
    for q in ['"', '\''] {
        if v.len() >= 2 && v.starts_with(q) && v.ends_with(q) {
            return &v[1..v.len() - 1];
        }
    }
    v
}

/// `KEY=value` lines of a dotenv-style block (`#` comments, optional
/// `export`, optional quotes).
pub fn env_lines(text: &str) -> Vec<(String, String)> {
    text.lines()
        .filter_map(|l| {
            let l = l.trim();
            let l = l.strip_prefix("export ").unwrap_or(l).trim_start();
            if l.starts_with('#') {
                return None;
            }
            let (k, v) = l.split_once('=')?;
            let k = k.trim();
            is_ident(k).then(|| (k.to_string(), unquote(v).to_string()))
        })
        .collect()
}

/// Split on whitespace, keeping quoted parts together (quotes are dropped).
pub fn shell_words(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut quote: Option<char> = None;
    let mut any = false;
    for c in s.chars() {
        match quote {
            Some(q) if c == q => quote = None,
            Some(_) => cur.push(c),
            None if c == '"' || c == '\'' => {
                quote = Some(c);
                any = true;
            }
            None if c.is_whitespace() => {
                if any || !cur.is_empty() {
                    out.push(std::mem::take(&mut cur));
                    any = false;
                }
            }
            None => cur.push(c),
        }
    }
    if any || !cur.is_empty() {
        out.push(cur);
    }
    out
}

fn list(v: &str) -> Vec<String> {
    v.split(',')
        .map(|x| x.trim().to_string())
        .filter(|x| !x.is_empty())
        .collect()
}

/// Apply one `key: value` settings line to `t`. Keys are lowercase on
/// purpose, so prose such as "Requires: Docker" stays description.
fn setting(line: &str, t: &mut Task) -> bool {
    let Some((key, value)) = line.trim().split_once(':') else {
        return false;
    };
    let value = value.trim();
    if value.is_empty() || !line.starts_with(key) {
        return false;
    }
    match key {
        "requires" => t.requires.extend(list(value)),
        "dir" => t.dir = Some(unquote(value).to_string()),
        "env" => {
            let pairs: Vec<(String, String)> = shell_words(value)
                .iter()
                .filter_map(|w| {
                    let (k, v) = w.split_once('=')?;
                    is_ident(k).then(|| (k.to_string(), v.to_string()))
                })
                .collect();
            if pairs.is_empty() {
                return false;
            }
            for (k, v) in pairs {
                set_var(&mut t.vars, &k, &v);
            }
        }
        "args" => {
            let specs: Vec<ArgSpec> = list(value)
                .iter()
                .map(|a| match a.split_once('=') {
                    Some((n, d)) => ArgSpec {
                        name: n.trim().to_string(),
                        default: Some(unquote(d).to_string()),
                    },
                    None => ArgSpec {
                        name: a.clone(),
                        default: None,
                    },
                })
                .collect();
            if specs.iter().any(|a| !is_ident(&a.name)) {
                return false;
            }
            t.args.extend(specs);
        }
        "sources" => t.sources.extend(list(value)),
        "generates" => t.generates.extend(list(value)),
        _ => return false,
    }
    true
}

/// Move the settings lines of a paragraph into `t`; the rest is returned
/// (the paragraph itself, untouched, when it has none).
fn take_settings(paragraph: &str, t: &mut Task) -> String {
    let kept: Vec<&str> = paragraph.lines().filter(|l| !setting(l, t)).collect();
    if kept.len() == paragraph.lines().count() {
        return paragraph.to_string();
    }
    kept.join("\n")
}

/// ` ```bash pipefail` → (`bash`, [`pipefail`]). The language keeps its case.
fn split_info(info: Option<&str>) -> (Option<String>, Vec<String>) {
    let mut words = info.unwrap_or("").split_whitespace();
    let lang = words.next().map(str::to_string);
    (lang, words.map(str::to_string).collect())
}

/// Parse fscripts.md content (TOC already stripped).
pub fn parse(md: &str) -> Parsed {
    let toks = blocks(md);
    let mut cats: Vec<Category> = Vec::new();
    let mut all = Vec::new();
    let mut current = String::new();
    let mut order = 0;
    let mut env: Option<String> = None;
    let mut in_guide = false;
    let mut vars: Vec<(String, String)> = Vec::new();

    fn ensure<'a>(cats: &'a mut Vec<Category>, name: &str) -> &'a mut Category {
        if let Some(i) = cats.iter().position(|c| c.name == name) {
            return &mut cats[i];
        }
        cats.push(Category {
            name: name.into(),
            ..Default::default()
        });
        cats.last_mut().unwrap()
    }

    for (i, b) in toks.iter().enumerate() {
        match b {
            Block::Code(Some(info), code, _) if cats.is_empty() && !in_guide && info == "env" => {
                for (k, v) in env_lines(code) {
                    set_var(&mut vars, &k, &v);
                }
            }
            Block::Heading(1, text) if is_agent_guide(text) => in_guide = true,
            Block::Heading(2, _) if in_guide => {}
            Block::Heading(1, text) => {
                in_guide = false;
                order = 0;
                env = None;
                current = text.clone();
                let c = ensure(&mut cats, &current);
                if let Some(Block::Paragraph(p)) = toks.get(i + 1) {
                    c.description = p.clone();
                }
            }
            Block::Heading(2, text) => {
                if let Some(e) = env_section(text) {
                    env = Some(e.to_string());
                    continue;
                }
                let mut t = Task {
                    name: text.clone(),
                    order,
                    env: env.clone(),
                    category: current.clone(),
                    ..Default::default()
                };
                order += 1;
                // Paragraphs made only of settings lines are skipped, so the
                // description + code block shape stays what the JS parser took.
                let mut rest = toks[i + 1..].iter().peekable();
                let mut para: Option<String> = None;
                while let Some(Block::Paragraph(p)) = rest.peek() {
                    let text = take_settings(p, &mut t);
                    rest.next();
                    if !text.trim().is_empty() {
                        para = Some(text);
                        break;
                    }
                }
                while let Some(Block::Paragraph(p)) = rest.peek() {
                    if !take_settings(p, &mut Task::default()).trim().is_empty() {
                        break;
                    }
                    take_settings(p, &mut t);
                    rest.next();
                }
                if let Some(Block::Code(info, code, line)) = rest.peek() {
                    let (lang, flags) = split_info(info.as_deref());
                    t.description = para.unwrap_or_default();
                    t.lang = lang;
                    t.flags = flags;
                    t.script = code.clone();
                    t.line = *line;
                }
                all.push(t.clone());
                let c = ensure(&mut cats, &current);
                if let Some(existing) = c.tasks.iter_mut().find(|x| x.name == t.name) {
                    *existing = t;
                } else {
                    c.tasks.push(t);
                }
            }
            _ => {}
        }
    }
    Parsed {
        categories: cats,
        all_tasks: all,
        vars,
    }
}

/// Things in the file that are allowed but probably not meant: the same task
/// twice, a task above the first `#` group, a task without a runnable block.
pub fn lint(parsed: &Parsed) -> Vec<String> {
    let mut out = Vec::new();
    let tasks = &parsed.all_tasks;
    for (i, t) in tasks.iter().enumerate() {
        let twice = tasks[..i]
            .iter()
            .any(|o| o.name == t.name && o.env == t.env && o.category == t.category);
        let later = tasks[i + 1..]
            .iter()
            .any(|o| o.name == t.name && o.env == t.env);
        if !twice && later {
            out.push(format!(
                "task '{}' is defined more than once{}: `fsr run` uses the first",
                t.name,
                t.env
                    .as_deref()
                    .map(|e| format!(" for env {e}"))
                    .unwrap_or_default()
            ));
        }
        if t.category.is_empty() {
            out.push(format!(
                "task '{}' has no group: put a `# Group name` heading above it",
                t.name
            ));
        }
        if t.script.trim().is_empty() {
            out.push(format!(
                "task '{}' has no code block right under its heading or description",
                t.name
            ));
        } else if crate::interp::lookup(t.lang.as_deref()).is_none() && !t.script.starts_with("#!")
        {
            out.push(format!(
                "task '{}' is a `{}` block, which fsr can't run",
                t.name,
                t.lang.as_deref().unwrap_or("")
            ));
        }
    }
    out
}

/// Port of `filterByEnv`: keep only tasks of the given profile; drop empty categories.
pub fn filter_by_env(parsed: &Parsed, env: &str) -> Parsed {
    let all: Vec<Task> = parsed
        .all_tasks
        .iter()
        .filter(|t| t.env.as_deref() == Some(env))
        .cloned()
        .collect();
    let categories = parsed
        .categories
        .iter()
        .filter_map(|c| {
            let mut tasks: Vec<Task> = Vec::new();
            for t in all.iter().filter(|t| t.category == c.name) {
                if let Some(e) = tasks.iter_mut().find(|x| x.name == t.name) {
                    *e = t.clone();
                } else {
                    tasks.push(t.clone());
                }
            }
            (!tasks.is_empty()).then(|| Category { tasks, ..c.clone() })
        })
        .collect();
    Parsed {
        categories,
        all_tasks: all,
        vars: parsed.vars.clone(),
    }
}

/// Strip a generated TOC (everything up to `<!-- end toc -->`), as JS does.
pub fn strip_toc(data: &str) -> &str {
    let parts: Vec<&str> = data.split("<!-- end toc -->").collect();
    if parts.len() == 2 { parts[1] } else { parts[0] }
}

/// Port of `parseScriptFile`: read `<dir>/fscripts.md`. `Ok(None)` when missing.
pub fn parse_script_file(dir: &Path, env: Option<&str>) -> std::io::Result<Option<Parsed>> {
    let p = dir.join("fscripts.md");
    if !p.exists() {
        return Ok(None);
    }
    let data = std::fs::read_to_string(p)?;
    if data.is_empty() {
        return Ok(Some(Parsed::default()));
    }
    let body = strip_toc(&data);
    let mut parsed = parse(body);
    // Script lines are counted in the whole file, table of contents included.
    let skipped = data[..data.len() - body.len()].matches('\n').count();
    for t in parsed.all_tasks.iter_mut().chain(
        parsed
            .categories
            .iter_mut()
            .flat_map(|c| c.tasks.iter_mut()),
    ) {
        if t.line > 0 {
            t.line += skipped;
        }
    }
    Ok(Some(match env {
        Some(e) => filter_by_env(&parsed, e),
        None => parsed,
    }))
}

/// Ported from `tests/parsers/parse.test.js` and `tests/parsers/parseScriptsMd.test.js`.
#[cfg(test)]
mod tests {
    use super::*;
    fn md(lines: &[&str]) -> String {
        lines.join("\n")
    }
    fn find<'a>(p: &'a Parsed, n: &str) -> &'a Task {
        p.all_tasks.iter().find(|t| t.name == n).unwrap()
    }
    const ENV_MD: &[&str] = &[
        "# Deployment",
        "",
        "## [env:staging]",
        "",
        "## deploy:api",
        "",
        "Deploy to staging.",
        "",
        "```bash",
        "node deploy.js staging",
        "```",
        "",
        "## deploy:web",
        "",
        "```bash",
        "node web.js staging",
        "```",
        "",
        "## [env:production]",
        "",
        "## deploy:api",
        "",
        "Deploy to production.",
        "",
        "```bash",
        "node deploy.js production",
        "```",
        "",
    ];

    #[test]
    fn category_and_task_description() {
        let p = parse(&md(&[
            "# Group",
            "",
            "The group description.",
            "",
            "## task-a",
            "",
            "Does A.",
            "",
            "```bash",
            "echo a",
            "```",
            "",
        ]));
        assert_eq!(p.categories[0].name, "Group");
        assert_eq!(p.categories[0].description, "The group description.");
        let a = find(&p, "task-a");
        assert_eq!(
            (
                a.description.as_str(),
                a.lang.as_deref(),
                a.script.as_str(),
                a.order
            ),
            ("Does A.", Some("bash"), "echo a", 0)
        );
    }
    #[test]
    fn code_directly_under_heading() {
        let p = parse(&md(&[
            "# Group",
            "",
            "## task-b",
            "",
            "```javascript",
            "console.log(\"b\")",
            "```",
            "",
        ]));
        let b = find(&p, "task-b");
        assert_eq!(
            (b.description.as_str(), b.lang.as_deref(), b.script.as_str()),
            ("", Some("javascript"), "console.log(\"b\")")
        );
    }
    #[test]
    fn lonely_heading_has_empty_script() {
        let p = parse(&md(&["# Group", "", "## lonely", ""]));
        assert_eq!(find(&p, "lonely").script, "");
        assert_eq!(find(&p, "lonely").lang, None);
        assert_eq!(find(&p, "lonely").env, None);
    }
    #[test]
    fn env_sections() {
        let p = parse(&md(ENV_MD));
        assert!(p.all_tasks.iter().all(|t| !t.name.starts_with("[env:")));
        let staging: Vec<_> = p
            .all_tasks
            .iter()
            .filter(|t| t.env.as_deref() == Some("staging"))
            .map(|t| t.name.as_str())
            .collect();
        assert_eq!(staging, ["deploy:api", "deploy:web"]);
        let mut envs: Vec<_> = p
            .all_tasks
            .iter()
            .filter(|t| t.name == "deploy:api")
            .map(|t| t.env.clone().unwrap())
            .collect();
        envs.sort();
        assert_eq!(envs, ["production", "staging"]);
        // category.tasks: last definition wins
        let c = &p.categories[0];
        assert_eq!(
            c.tasks
                .iter()
                .find(|t| t.name == "deploy:api")
                .unwrap()
                .env
                .as_deref(),
            Some("production")
        );
    }
    #[test]
    fn env_reset_and_scoping() {
        let p = parse(&md(&[
            "# Section A",
            "",
            "## [env:dev]",
            "",
            "## task-a",
            "",
            "```bash",
            "echo a",
            "```",
            "",
            "# Section B",
            "",
            "## task-b",
            "",
            "```bash",
            "echo b",
            "```",
            "",
        ]));
        assert_eq!(find(&p, "task-a").env.as_deref(), Some("dev"));
        assert_eq!(find(&p, "task-b").env, None);
        let p = parse(&md(&[
            "# Group",
            "",
            "## early-task",
            "",
            "```bash",
            "echo early",
            "```",
            "",
            "## [env:prod]",
            "",
            "## late-task",
            "",
            "```bash",
            "echo late",
            "```",
            "",
        ]));
        assert_eq!(find(&p, "early-task").env, None);
        assert_eq!(find(&p, "late-task").env.as_deref(), Some("prod"));
        let p = parse(&md(&[
            "# Group",
            "",
            "## [env:my-env.v2]",
            "",
            "## some-task",
            "",
            "```bash",
            "echo hi",
            "```",
            "",
        ]));
        assert_eq!(find(&p, "some-task").env.as_deref(), Some("my-env.v2"));
    }
    #[test]
    fn filter_by_env_keeps_per_env_versions() {
        let p = parse(&md(ENV_MD));
        let s = filter_by_env(&p, "staging");
        assert_eq!(s.all_tasks.len(), 2);
        assert_eq!(
            s.categories[0]
                .tasks
                .iter()
                .find(|t| t.name == "deploy:api")
                .unwrap()
                .script,
            "node deploy.js staging"
        );
        assert!(filter_by_env(&p, "nope").categories.is_empty());
    }
    #[test]
    fn agent_guide_section_holds_no_tasks() {
        let p = parse(&md(&[
            "# Agent Guide",
            "",
            "Rules for agents.",
            "",
            "## Commits",
            "",
            "Use Conventional Commits.",
            "",
            "```bash",
            "# a comment, not a heading",
            "git commit -m 'feat: x'",
            "```",
            "",
            "## Branches",
            "",
            "# Build",
            "",
            "Compile.",
            "",
            "## build",
            "",
            "```bash",
            "cargo build",
            "```",
            "",
        ]));
        let cats: Vec<_> = p.categories.iter().map(|c| c.name.as_str()).collect();
        assert_eq!(cats, ["Build"]);
        let tasks: Vec<_> = p.all_tasks.iter().map(|t| t.name.as_str()).collect();
        assert_eq!(tasks, ["build"]);
        assert_eq!(find(&p, "build").order, 0);
    }
    #[test]
    fn agent_guide_heading_variants() {
        for h in [
            "Agent Guide",
            "agent guide",
            "🤖 Agent Guide",
            "  Agent   Guide ",
        ] {
            assert!(is_agent_guide(h), "{h}");
        }
        for h in [
            "Agents",
            "Agent",
            "Agent Guides",
            "Agent Guide Tasks",
            "Build",
        ] {
            assert!(!is_agent_guide(h), "{h}");
        }
    }
    #[test]
    fn other_agent_categories_keep_their_tasks() {
        let p = parse(&md(&[
            "# Agents",
            "",
            "## agents:start",
            "",
            "```bash",
            "node agents.js",
            "```",
            "",
        ]));
        assert_eq!(p.categories[0].name, "Agents");
        assert_eq!(find(&p, "agents:start").script, "node agents.js");
    }
    #[test]
    fn settings_lines_are_not_description() {
        let p = parse(&md(&[
            "# Build",
            "",
            "## bundle",
            "",
            "Bundles the app.",
            "requires: clean, compile",
            "",
            "dir: packages/web",
            "env: NODE_ENV=production MSG=\"hello world\"",
            "args: target, tag=latest",
            "sources: src/**/*.ts, package.json",
            "generates: dist/app.js",
            "",
            "```bash pipefail",
            "build {{target}}",
            "```",
            "",
        ]));
        let t = find(&p, "bundle");
        assert_eq!(t.description, "Bundles the app.");
        assert_eq!(t.requires, ["clean", "compile"]);
        assert_eq!(t.dir.as_deref(), Some("packages/web"));
        assert_eq!(
            t.vars,
            vec![
                ("NODE_ENV".to_string(), "production".to_string()),
                ("MSG".to_string(), "hello world".to_string())
            ]
        );
        assert_eq!(
            t.args,
            vec![
                ArgSpec {
                    name: "target".into(),
                    default: None
                },
                ArgSpec {
                    name: "tag".into(),
                    default: Some("latest".into())
                }
            ]
        );
        assert_eq!(t.sources, ["src/**/*.ts", "package.json"]);
        assert_eq!(t.generates, ["dist/app.js"]);
        assert_eq!(
            (t.lang.as_deref(), t.flags.as_slice()),
            (Some("bash"), &["pipefail".to_string()][..])
        );
        assert_eq!(t.script, "build {{target}}");
        assert_eq!(t.line, 15);
    }
    #[test]
    fn prose_that_looks_like_settings_stays_prose() {
        let p = parse(&md(&[
            "# G",
            "",
            "## t",
            "",
            "Requires: Docker. See dir: notes below.",
            "",
            "```bash",
            "echo",
            "```",
            "",
            "## only-settings",
            "",
            "requires: t",
            "",
            "```bash",
            "echo",
            "```",
            "",
        ]));
        let t = find(&p, "t");
        assert_eq!(t.description, "Requires: Docker. See dir: notes below.");
        assert!(t.requires.is_empty() && t.dir.is_none());
        let o = find(&p, "only-settings");
        assert_eq!((o.description.as_str(), o.script.as_str()), ("", "echo"));
        assert_eq!(o.requires, ["t"]);
    }
    #[test]
    fn env_block_above_the_first_heading_holds_variables() {
        let p = parse(&md(&[
            "```env",
            "# shared",
            "APP=web",
            "export PORT=\"3000\"",
            "```",
            "",
            "# G",
            "",
            "## t",
            "",
            "```env",
            "NOT=a variable",
            "```",
            "",
        ]));
        assert_eq!(
            p.vars,
            vec![
                ("APP".to_string(), "web".to_string()),
                ("PORT".to_string(), "3000".to_string())
            ]
        );
        assert_eq!(find(&p, "t").script, "NOT=a variable");
    }
    #[test]
    fn lint_reports_duplicates_and_unrunnable_tasks() {
        let p = parse(&md(&[
            "## orphan",
            "",
            "```bash",
            "echo",
            "```",
            "",
            "# G",
            "",
            "## twice",
            "",
            "```bash",
            "echo 1",
            "```",
            "",
            "## twice",
            "",
            "```bash",
            "echo 2",
            "```",
            "",
            "## empty",
            "",
            "## data",
            "",
            "```json",
            "{}",
            "```",
            "",
        ]));
        let l = lint(&p).join("\n");
        assert!(l.contains("'orphan' has no group"), "{l}");
        assert!(l.contains("'twice' is defined more than once"), "{l}");
        assert!(l.contains("'empty' has no code block"), "{l}");
        assert!(l.contains("'data' is a `json` block"), "{l}");
        assert_eq!(lint(&p).len(), 4, "{l}");
    }
    #[test]
    fn script_lines_count_from_the_top_of_the_file() {
        let d = tempfile::tempdir().unwrap();
        std::fs::write(
            d.path().join("fscripts.md"),
            "- [x](#x)\n<!-- end toc -->\n\n# G\n\n## x\n\n```bash\necho\n```\n",
        )
        .unwrap();
        let p = parse_script_file(d.path(), None).unwrap().unwrap();
        assert_eq!(p.all_tasks[0].line, 9);
    }
    #[test]
    fn parse_script_file_missing_empty_and_toc() {
        let d = tempfile::tempdir().unwrap();
        assert!(parse_script_file(d.path(), None).unwrap().is_none());
        std::fs::write(d.path().join("fscripts.md"), "").unwrap();
        assert_eq!(
            parse_script_file(d.path(), None).unwrap().unwrap(),
            Parsed::default()
        );
        std::fs::write(
            d.path().join("fscripts.md"),
            "- [x](#x)\n<!-- end toc -->\n\n# G\n\n## x\n\n```bash\necho\n```\n",
        )
        .unwrap();
        let p = parse_script_file(d.path(), None).unwrap().unwrap();
        assert_eq!(p.all_tasks.len(), 1);
    }
}
