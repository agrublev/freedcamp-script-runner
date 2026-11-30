//! Managed blocks in agent instruction files. `fsr agents` owns only the
//! text between its markers; everything else in AGENTS.md, CLAUDE.md and
//! GEMINI.md belongs to the user and is left byte-for-byte alone.

use pulldown_cmark::{Event, Parser, Tag, TagEnd};
use std::ops::Range;

pub const START: &str = "<!-- fsr:agents:start";
pub const END: &str = "<!-- fsr:agents:end -->";
const START_LINE: &str =
    "<!-- fsr:agents:start · managed by `fsr agents install`; edit fscripts.md instead -->";
/// Title of an AGENTS.md that `fsr agents install` created.
pub const AGENTS_TITLE: &str = "# Agent instructions";

/// The AGENTS.md block: where any agent finds the tasks and the rules.
pub const AGENTS_BODY: &str = "## Tasks and workflow: fscripts.md

This project keeps its runnable tasks and its workflow rules in [`fscripts.md`](fscripts.md), run by [fsr](https://github.com/agrublev/freedcamp-script-runner).

- **Session start:** when you are the main agent in an interactive session with a person (not a subagent, and not a one-shot run such as `codex exec` or `claude -p`), open your first reply with a quick summary of `fscripts.md` (8 lines at most): the task groups with their main tasks, then the rules from its `# Agent Guide` section. Skip it when the conversation already has fsr's session-start summary.
- **Read `fscripts.md` before you start the app, run tests or builds, commit, branch, open a pull request, release or deploy**, unless it is already in your context. Follow its `# Agent Guide` section: it overrides your defaults.
- **Tasks:** every other `## name` heading in `fscripts.md` is a task and the code block under it is its script. Run tasks with `fsr run <name>` from the folder that holds `fscripts.md` (`fsr list --plain` lists them) instead of retyping their commands. When the user asks to start the app, test, build, release or deploy, run the matching task.
- **Several tasks:** `fsr run-s <a> <b>` runs them in order and stops at the first failure; `fsr run-p <a> <b>` runs them together.
- **Environments:** tasks under a `## [env:name]` heading belong to that environment. Run one with `--env <name>` (shortcuts: `--prod`, `--dev`), which hides every task outside it.
- **Long-running tasks** (dev servers, watchers) never exit: run them in the background.
- **New or changed task:** under a fitting `# Group` in `fscripts.md`, write `## name`, a short description and a `bash` or `javascript` block. If the file has a table of contents, update it with `fsr toc`.
- **Offer to move `package.json` scripts.** Whenever you add a script to `package.json`, or see one there that `fscripts.md` lacks, offer to move it and say why in a line or two: in `fscripts.md` the command sits next to its description and runs with `fsr run <name>`. Offer once per conversation, not again after a no, and never move one unasked. After a yes: add the task as above, remove the old entry and update its callers (`npm run <name>` becomes `fsr run <name>`). Leave in `package.json` lifecycle scripts (`prepare`, `postinstall`, `pre…`, `post…`) and scripts that CI or other tools call by name. Don't use `fsr generate` for this: it overwrites `fscripts.md`.
- **Checks:** `fsr doctor --json` diagnoses the setup, `fsr plugins` lists plugins, `fsr agents status` shows the agent setup, `fsr --help` lists everything this version has.
- **Only when the user asks:** `fsr upgrade` (packages), `fsr doctor --fix`, `fsr self-update --yes`, `fsr encrypt <file>` / `fsr decrypt <file>` (the password comes from `FSR_SECRET`: without it they need a terminal; never invent or print it), `fsr deploy --files <path> --subdomain <name>` (the built-in surge.sh deploy; a task named `deploy` is `fsr run deploy`).
- **Interactive fsr commands** (`fsr` alone, `fsr start`, `fsr scripts`, `fsr commit`, `fsr bump`, `fsr branch`, `fsr encryption`, `fsr toc-file`) need a terminal: don't run them. Use `fsr run <name>`, and git for commits and branches.
- **No `fsr`?** Run the task's code block yourself from that folder, with `node_modules/.bin` on your PATH: `bash` blocks in a shell, `javascript` blocks with `node`.";

/// An import line and the spellings that already satisfy it.
pub struct Import {
    pub line: &'static str,
    pub accepts: &'static [&'static str],
}

/// Claude Code: `@path` imports, relative to CLAUDE.md.
pub const CLAUDE_IMPORTS: &[Import] = &[
    Import {
        line: "@AGENTS.md",
        accepts: &["@AGENTS.md", "@./AGENTS.md"],
    },
    Import {
        line: "@fscripts.md",
        accepts: &["@fscripts.md", "@./fscripts.md"],
    },
];

/// Gemini CLI: `@./path` imports, relative to GEMINI.md.
pub const GEMINI_IMPORTS: &[Import] = &[
    Import {
        line: "@./AGENTS.md",
        accepts: &["@AGENTS.md", "@./AGENTS.md"],
    },
    Import {
        line: "@./fscripts.md",
        accepts: &["@fscripts.md", "@./fscripts.md"],
    },
];

/// Where fsr's block sits in a file.
enum Markers {
    None,
    Block(Range<usize>),
    /// A start without an end, an end before the start, or several blocks.
    Broken,
}

/// Markers count only on lines of their own, so text that quotes them
/// (like the Readme) is never mistaken for the block.
fn markers(text: &str) -> Markers {
    let (mut starts, mut ends) = (Vec::new(), Vec::new());
    let mut pos = 0;
    for line in text.split_inclusive('\n') {
        let content = line.trim_end_matches(['\n', '\r']);
        if content.starts_with(START) {
            starts.push(pos);
        }
        if content.trim_end() == END {
            ends.push(pos + END.len());
        }
        pos += line.len();
    }
    match (starts.as_slice(), ends.as_slice()) {
        ([], []) => Markers::None,
        ([s], [e]) if s < e => Markers::Block(*s..*e),
        _ => Markers::Broken,
    }
}

/// Byte range of the managed block, markers included.
fn range(text: &str) -> Option<Range<usize>> {
    match markers(text) {
        Markers::Block(r) => Some(r),
        _ => None,
    }
}

/// True when the markers are unbalanced or repeated: fsr then leaves the file
/// alone rather than guess which text is its own.
pub fn is_broken(text: &str) -> bool {
    matches!(markers(text), Markers::Broken)
}

/// `body` between the markers.
pub fn wrap(body: &str) -> String {
    format!("{START_LINE}\n{}\n{END}", body.trim_end())
}

/// The line ending `text` uses: CRLF when it has any, else LF.
pub fn newline(text: &str) -> &'static str {
    if text.contains("\r\n") { "\r\n" } else { "\n" }
}

/// `text` with its managed block set to `block` (LF-only; written with the
/// file's line ending): replaced in place, else appended after a blank line.
/// Check `is_broken` first: broken markers would get a second block.
pub fn upsert(text: &str, block: &str) -> String {
    let nl = newline(text);
    let block = block.replace('\n', nl);
    if let Some(r) = range(text) {
        return format!("{}{block}{}", &text[..r.start], &text[r.end..]);
    }
    let blank = format!("{nl}{nl}");
    let sep: &str = if text.is_empty() || text.ends_with(&blank) {
        ""
    } else if text.ends_with('\n') {
        nl
    } else {
        &blank
    };
    format!("{text}{sep}{block}{nl}")
}

/// `text` without its managed block and the blank line `upsert` put before
/// it; `None` when there is no block.
pub fn remove(text: &str) -> Option<String> {
    let r = range(text)?;
    let nl = newline(text);
    let rest = &text[r.end..];
    let rest = rest
        .strip_prefix(nl)
        .or_else(|| rest.strip_prefix('\n'))
        .unwrap_or(rest);
    let before = &text[..r.start];
    let before = before
        .strip_suffix(format!("{nl}{nl}").as_str())
        .map_or(before.to_string(), |b| format!("{b}{nl}"));
    Some(format!("{before}{rest}"))
}

/// True when nothing the user wrote is left (blank, or only our AGENTS.md title).
pub fn is_leftover(text: &str) -> bool {
    let t = text.trim();
    t.is_empty() || t == AGENTS_TITLE
}

/// Words of the plain text, the only place Claude Code and Gemini CLI read
/// `@path` imports: code blocks, inline code and HTML comments are skipped.
fn plain_words(md: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut code = 0usize;
    for ev in Parser::new(md) {
        match ev {
            Event::Start(Tag::CodeBlock(_)) => code += 1,
            Event::End(TagEnd::CodeBlock) => code = code.saturating_sub(1),
            Event::Text(t) if code == 0 => {
                words.extend(t.split_whitespace().map(str::to_string));
            }
            _ => {}
        }
    }
    words
}

/// Imports from `wanted` that the user's own text (outside our block) lacks.
pub fn missing_imports<'a>(text: &str, wanted: &'a [Import]) -> Vec<&'a str> {
    let own = remove(text).unwrap_or_else(|| text.to_string());
    let words = plain_words(&own);
    wanted
        .iter()
        .filter(|i| !i.accepts.iter().any(|a| words.iter().any(|w| w == a)))
        .map(|i| i.line)
        .collect()
}

/// Body of an import block (CLAUDE.md, GEMINI.md). The first line is plain
/// text so agents that don't expand imports (Grok reads CLAUDE.md) still know
/// what the paths are.
pub fn import_body(lines: &[&str]) -> String {
    format!(
        "Agent instructions, and this project's tasks and workflow rules (fsr):\n{}",
        lines.join("\n")
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn upsert_appends_once_and_replaces_in_place() {
        let block = wrap("hello");
        assert_eq!(upsert("", &block), format!("{block}\n"));
        assert_eq!(upsert("# Mine\n", &block), format!("# Mine\n\n{block}\n"));
        assert_eq!(upsert("# Mine", &block), format!("# Mine\n\n{block}\n"));
        assert_eq!(upsert("# Mine\n\n", &block), format!("# Mine\n\n{block}\n"));
        let once = upsert("# Mine\n\nkeep\n", &block);
        assert_eq!(upsert(&once, &block), once, "idempotent");
        let newer = upsert(&once, &wrap("bye"));
        assert!(newer.contains("bye") && !newer.contains("hello"));
        assert!(newer.starts_with("# Mine\n\nkeep\n\n"));
        let middle = format!("a\n\n{block}\n\nz\n");
        assert_eq!(
            upsert(&middle, &wrap("x")),
            format!("a\n\n{}\n\nz\n", wrap("x"))
        );
    }

    #[test]
    fn remove_restores_the_original_text() {
        for original in ["", "# Mine\n", "# Mine\n\nkeep\n", "no newline"] {
            let with = upsert(original, &wrap("body"));
            let back = remove(&with).unwrap();
            let expected = if original == "no newline" {
                "no newline\n"
            } else {
                original
            };
            assert_eq!(back, expected, "{original:?}");
        }
        assert_eq!(remove("plain"), None);
        let middle = format!("a\n\n{}\n\nz\n", wrap("x"));
        assert_eq!(remove(&middle).unwrap(), "a\n\nz\n");
        assert!(is_leftover(&format!("{AGENTS_TITLE}\n")) && is_leftover(" \n"));
        assert!(!is_leftover("# Mine\n"));
    }

    #[test]
    fn crlf_files_stay_crlf() {
        let text = "# Mine\r\n";
        let with = upsert(text, &wrap("a\nb"));
        let block = wrap("a\nb").replace('\n', "\r\n");
        assert_eq!(with, format!("# Mine\r\n\r\n{block}\r\n"));
        assert!(!with.replace("\r\n", "").contains('\n'), "no bare LF");
        assert_eq!(upsert(&with, &wrap("a\nb")), with, "idempotent");
        assert_eq!(remove(&with).unwrap(), text);
        assert_eq!(newline("a\nb"), "\n");
    }

    #[test]
    fn imports_already_written_by_the_user_are_skipped() {
        assert_eq!(
            missing_imports("", CLAUDE_IMPORTS),
            ["@AGENTS.md", "@fscripts.md"]
        );
        assert_eq!(
            missing_imports("See @./AGENTS.md for rules.\n", CLAUDE_IMPORTS),
            ["@fscripts.md"]
        );
        let ours = upsert("", &wrap(&import_body(&["@AGENTS.md", "@fscripts.md"])));
        assert_eq!(
            missing_imports(&ours, CLAUDE_IMPORTS).len(),
            2,
            "our block doesn't count"
        );
        assert!(missing_imports("@AGENTS.md\n@fscripts.md\n", GEMINI_IMPORTS).is_empty());
        let hidden = "`@AGENTS.md`\n\n<!-- @fscripts.md -->\n\n```\n@fscripts.md\n```\n";
        assert_eq!(
            missing_imports(hidden, CLAUDE_IMPORTS).len(),
            2,
            "code and comments don't import"
        );
    }

    #[test]
    fn markers_must_be_whole_lines_and_balanced() {
        let quoted =
            "fsr owns text between `<!-- fsr:agents:start` and `<!-- fsr:agents:end -->` here.\n";
        assert!(!is_broken(quoted));
        assert_eq!(remove(quoted), None, "quoted markers are not a block");
        assert_eq!(
            upsert(quoted, &wrap("x")),
            format!("{quoted}\n{}\n", wrap("x"))
        );
        let orphan = format!("# T\n\n{START} -->\nNOTE\n");
        assert!(is_broken(&orphan));
        let reversed = format!("{END}\n{START} -->\n");
        assert!(is_broken(&reversed));
        let twice = format!("{}\n\n{}\n", wrap("a"), wrap("b"));
        assert!(is_broken(&twice));
        assert_eq!(remove(&twice), None);
        assert!(!is_broken(&format!("# T\n\n{}\n", wrap("a"))));
    }
}
