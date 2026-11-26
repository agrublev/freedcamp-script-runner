//! Reading the `# Agent Guide` section of fscripts.md: find it and digest its
//! rules for the session summary (`starter` writes a new one).

use crate::parse::{heading_text, is_agent_guide};
use pulldown_cmark::{Event, HeadingLevel, Parser, Tag, TagEnd};
use std::ops::Range;

/// One `##` subsection of the guide, reduced to a line.
#[derive(Debug, Clone, PartialEq)]
pub struct Rule {
    pub title: String,
    pub digest: String,
}

/// The `# Agent Guide` section, digested.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Guide {
    /// First sentence of the text under the `# Agent Guide` heading.
    pub intro: String,
    pub rules: Vec<Rule>,
}

const DIGEST_MAX: usize = 100;

/// Start offset and text of every top-level `#` heading. Headings inside code
/// fences, lists or quotes don't count.
pub(super) fn h1s(md: &str) -> Vec<(usize, String)> {
    let mut depth = 0usize;
    let mut out = Vec::new();
    for (ev, r) in Parser::new(md).into_offset_iter() {
        match ev {
            Event::Start(tag) => {
                if depth == 0
                    && let Tag::Heading {
                        level: HeadingLevel::H1,
                        ..
                    } = tag
                {
                    out.push((r.start, heading_text(&md[r.clone()])));
                }
                depth += 1;
            }
            Event::End(_) => depth -= 1,
            _ => {}
        }
    }
    out
}

/// Byte range of the `# Agent Guide` section in `md` (TOC already stripped),
/// from its heading to the next top-level `#` heading.
pub fn section_range(md: &str) -> Option<Range<usize>> {
    let hs = h1s(md);
    let i = hs.iter().position(|(_, text)| is_agent_guide(text))?;
    Some(hs[i].0..hs.get(i + 1).map_or(md.len(), |h| h.0))
}

/// The guide in `md` (TOC already stripped), if it has one.
pub fn find(md: &str) -> Option<Guide> {
    section_range(md).map(|r| digest(&md[r]))
}

#[derive(PartialEq)]
enum Capture {
    None,
    Paragraph,
    List,
}

/// Give the pending rule its digest, or set the intro when no rule started yet.
fn finish(g: &mut Guide, pending: &mut Option<String>, seen_rule: bool, line: &str) {
    if let Some(title) = pending.take() {
        g.rules.push(Rule {
            title,
            digest: clip(line),
        });
    } else if !seen_rule && g.intro.is_empty() {
        g.intro = clip(line);
    }
}

/// Intro sentence plus one line per `##` rule: the first sentence of its first
/// paragraph, or its first list's items joined by `; `.
fn digest(section: &str) -> Guide {
    let mut g = Guide::default();
    let (mut depth, mut seen_rule) = (0usize, false);
    let mut pending: Option<String> = None;
    let mut capture = Capture::None;
    let (mut text, mut items) = (String::new(), Vec::<String>::new());
    for (ev, r) in Parser::new(section).into_offset_iter() {
        match ev {
            Event::Start(tag) => {
                if depth == 0 {
                    match tag {
                        Tag::Heading {
                            level: HeadingLevel::H2,
                            ..
                        } => {
                            if let Some(title) = pending.take() {
                                g.rules.push(Rule {
                                    title,
                                    digest: String::new(),
                                });
                            }
                            pending = Some(heading_text(&section[r]));
                            seen_rule = true;
                        }
                        Tag::Paragraph => (capture, text) = (Capture::Paragraph, String::new()),
                        Tag::List(_) => (capture, items) = (Capture::List, Vec::new()),
                        _ => {}
                    }
                } else if depth == 1 && capture == Capture::List && matches!(tag, Tag::Item) {
                    items.push(String::new());
                }
                depth += 1;
            }
            Event::End(end) => {
                depth -= 1;
                if depth == 0 {
                    match end {
                        TagEnd::Paragraph if capture == Capture::Paragraph => {
                            finish(&mut g, &mut pending, seen_rule, &first_sentence(&text))
                        }
                        TagEnd::List(_) if capture == Capture::List => {
                            finish(&mut g, &mut pending, seen_rule, &items.join("; "))
                        }
                        _ => {}
                    }
                    capture = Capture::None;
                }
            }
            Event::Text(t) | Event::Code(t) => push(&capture, &mut text, &mut items, &t),
            Event::SoftBreak | Event::HardBreak => push(&capture, &mut text, &mut items, " "),
            _ => {}
        }
    }
    if let Some(title) = pending {
        g.rules.push(Rule {
            title,
            digest: String::new(),
        });
    }
    g
}

/// Append inline text to whatever is being captured.
fn push(capture: &Capture, text: &mut String, items: &mut [String], s: &str) {
    match capture {
        Capture::Paragraph => text.push_str(s),
        Capture::List => {
            if let Some(i) = items.last_mut() {
                i.push_str(s);
            }
        }
        Capture::None => {}
    }
}

fn collapse(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Text up to the first `.`, `!` or `?` that ends a sentence.
fn first_sentence(s: &str) -> String {
    let s = collapse(s);
    for (i, c) in s.char_indices() {
        let end = i + c.len_utf8();
        if matches!(c, '.' | '!' | '?') && s[end..].chars().next().is_none_or(char::is_whitespace) {
            return s[..end].to_string();
        }
    }
    s
}

/// Whitespace collapsed, cut to `DIGEST_MAX` characters with an ellipsis.
fn clip(s: &str) -> String {
    let s = collapse(s);
    if s.chars().count() <= DIGEST_MAX {
        return s;
    }
    let cut: String = s.chars().take(DIGEST_MAX - 1).collect();
    format!("{}…", cut.trim_end())
}

#[cfg(test)]
mod tests {
    use super::*;

    const GUIDE: &str = "# Fun\n\n## awesome\n\n```bash\necho\n```\n\n# 🤖 Agent Guide\n\nRules for agents. More text.\n\n## Commits\n\nUse Conventional Commits. Keep them small.\n\n```bash\n# not a heading\ngit commit\n```\n\n## Requests\n\n- start: `fsr run start`\n- test: `fsr run test`\n\n## Empty\n\n# Build\n\n## build\n\n```bash\ncargo build\n```\n";

    #[test]
    fn section_stops_at_the_next_real_h1() {
        let r = section_range(GUIDE).unwrap();
        let s = &GUIDE[r];
        assert!(s.starts_with("# 🤖 Agent Guide\n"), "{s}");
        assert!(
            s.contains("# not a heading") && !s.contains("# Build"),
            "{s}"
        );
        let tail = "# Agent Guide\n\nLast.\n";
        assert_eq!(section_range(tail), Some(0..tail.len()));
        assert_eq!(section_range("# Build\n\n## b\n"), None);
        assert!(section_range("Agent Guide\n===========\n\nSetext.\n").is_some());
        assert_eq!(section_range("```md\n# Agent Guide\n```\n"), None);
    }

    #[test]
    fn digest_reads_intro_and_rules() {
        let g = find(GUIDE).unwrap();
        assert_eq!(g.intro, "Rules for agents.");
        let rules: Vec<(&str, &str)> = g
            .rules
            .iter()
            .map(|r| (r.title.as_str(), r.digest.as_str()))
            .collect();
        assert_eq!(
            rules,
            [
                ("Commits", "Use Conventional Commits."),
                ("Requests", "start: fsr run start; test: fsr run test"),
                ("Empty", ""),
            ]
        );
    }

    #[test]
    fn sentences_and_clipping() {
        assert_eq!(first_sentence("A b.c d. E"), "A b.c d.");
        assert_eq!(first_sentence("No  end\nhere"), "No end here");
        assert_eq!(first_sentence("Why? Because"), "Why?");
        let long = "x".repeat(150);
        let c = clip(&long);
        assert_eq!(c.chars().count(), DIGEST_MAX);
        assert!(c.ends_with('…'));
    }
}
