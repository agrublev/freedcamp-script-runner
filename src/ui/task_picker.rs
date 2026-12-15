//! `fsr start`: the task dashboard (SPEC §1, §5). A thin layer over
//! [`Dashboard`]: "★ Recent" first (when there are recent tasks), then one
//! group per fscripts.md category with an emoji chosen from its name. Enter,
//! a click or a search hit returns the task name, exactly as before.

use super::chrome::Status;
use super::clipboard::Copier;
use super::dashboard::{Context, Dashboard, Entry, Group, Labels};
use super::menu::MenuContext;
use super::theme::{Role, Theme};
use super::{Input, Picker};
use crate::parse::{Parsed, Task};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;

/// `"name   ~   sub"` → (label, sublabel). Also used by the autocomplete.
pub fn parse_opt(opt: &str) -> (String, String) {
    match opt.split_once("   ~   ") {
        Some((a, b)) => (a.trim().into(), b.trim().into()),
        None => (opt.trim().into(), String::new()),
    }
}

/// Icon of the Recent group (tinted amber).
pub const RECENT_ICON: &str = "★";
/// Title of the group of tasks that sit before the first `# Category`.
pub const ROOT_TITLE: &str = "Tasks";

/// Group icons by keyword (SPEC §5), checked in order. A rule matches when
/// a whole word of the group name equals one of its stems, case-insensitively
/// (so "Docker" is not "doc" and "Functions" is not "fun"). Every icon is a
/// single-codepoint, width-2 emoji.
pub const GROUP_ICONS: &[(&[&str], &str)] = &[
    (&["build", "builds", "compile"], "🔨"),
    (&["dev", "develop", "development"], "💻"),
    (&["start", "run", "serve"], "🚀"),
    (&["test", "tests", "testing"], "🧪"),
    (&["release", "releases", "publish"], "📦"),
    (&["deploy", "deploys", "deployment"], "🚢"),
    (&["doc", "docs", "documentation"], "📚"),
    (&["web", "website", "site"], "🌐"),
    (&["lint", "format", "fmt"], "🧹"),
    (&["db", "database", "data"], "💾"),
    (&["fun"], "🎉"),
    (&["clean", "cleanup"], "🧽"),
    (&["security", "encrypt", "encryption", "secrets"], "🔐"),
    (&["ci"], "🤖"),
    (&["docker"], "🐳"),
];

/// Icons cycled through by groups no keyword matches.
pub const DEFAULT_ICONS: [&str; 5] = ["📁", "🧩", "🔧", "🎯", "📌"];

/// The keyword icon of a group name, if any.
pub fn keyword_icon(title: &str) -> Option<&'static str> {
    let lower = title.to_lowercase();
    let words: Vec<&str> = lower
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect();
    GROUP_ICONS
        .iter()
        .find(|(keys, _)| keys.iter().any(|k| words.contains(k)))
        .map(|(_, icon)| *icon)
}

/// Icons for group names in order: keyword icons, else the next default.
pub fn group_icons<'a>(titles: impl IntoIterator<Item = &'a str>) -> Vec<&'static str> {
    let mut n = 0;
    titles
        .into_iter()
        .map(|t| {
            keyword_icon(t).unwrap_or_else(|| {
                n += 1;
                DEFAULT_ICONS[(n - 1) % DEFAULT_ICONS.len()]
            })
        })
        .collect()
}

/// The command that runs `name` the way Enter does: the runner picks the
/// first task with that name, so `--env <e>` is added when that task
/// belongs to environment `e` (then `fsr run <name> --env <e>` picks it too).
pub fn command_for(name: &str, all: &[Task]) -> String {
    match all
        .iter()
        .find(|t| t.name == name)
        .and_then(|t| t.env.as_ref())
    {
        Some(env) => format!("fsr run {name} --env {env}"),
        None => format!("fsr run {name}"),
    }
}

/// Remove CSI escape sequences (`ESC [ … final`) and any stray ESC.
fn strip_csi(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut it = s.chars().peekable();
    while let Some(c) = it.next() {
        if c != '\u{1b}' {
            out.push(c);
            continue;
        }
        if it.peek() == Some(&'[') {
            it.next();
            while let Some(&n) = it.peek() {
                it.next();
                if ('\u{40}'..='\u{7e}').contains(&n) {
                    break;
                }
            }
        }
    }
    out
}

/// One line of text: CSI stripped, whitespace collapsed.
fn one_line(s: &str) -> String {
    strip_csi(s)
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// The dashboard entry of a task. When the name occurs more than once
/// (`[env:…]` sections) everything comes from the first task with that name,
/// the one the runner runs (see [`command_for`]).
pub fn task_entry(t: &Task, all: &[Task]) -> Entry {
    let name = t.name.trim();
    let t = all.iter().find(|x| x.name == name).unwrap_or(t);
    let desc = strip_csi(t.description.trim());
    let summary = one_line(desc.lines().next().unwrap_or("")).replace('`', "");
    let mut e = Entry::new(name)
        .summary(summary)
        .detail(desc.trim())
        .command(command_for(name, all));
    if !t.script.trim().is_empty() {
        e = e.code(t.lang.clone().unwrap_or_default(), t.script.clone());
    }
    e
}

/// Recent entries from `"name   ~   when"` options (newest first). A name
/// with no task left in fscripts.md still shows, without detail or code.
fn recent_entries(p: &Parsed, recents: &[String]) -> Vec<Entry> {
    recents
        .iter()
        .map(|r| {
            let (name, when) = parse_opt(r);
            let e = match p.all_tasks.iter().find(|t| t.name.trim() == name) {
                Some(t) => task_entry(t, &p.all_tasks),
                None => Entry::new(name.clone()).command(command_for(&name, &p.all_tasks)),
            };
            e.meta(when)
        })
        .filter(|e| !e.name.is_empty())
        .collect()
}

/// Recent (when non-empty, left out of search: its tasks are searched in
/// their own groups), then one group per category.
pub fn groups(p: &Parsed, recents: &[String]) -> Vec<Group> {
    let mut out = Vec::new();
    let recent = recent_entries(p, recents);
    if !recent.is_empty() {
        let mut g = Group::new(RECENT_ICON, "Recent", recent);
        g.tint = Some(Role::Warn);
        g.skip_search = true;
        out.push(g);
    }
    let title = |n: &str| {
        if n.trim().is_empty() {
            ROOT_TITLE.to_string()
        } else {
            n.trim().to_string()
        }
    };
    let titles: Vec<String> = p.categories.iter().map(|c| title(&c.name)).collect();
    let icons = group_icons(titles.iter().map(String::as_str));
    for ((c, t), icon) in p.categories.iter().zip(titles).zip(icons) {
        let items = c
            .tasks
            .iter()
            .map(|x| task_entry(x, &p.all_tasks))
            .collect();
        out.push(Group::new(icon, t, items));
    }
    out
}

/// Header: the project as in the menu, row 3 = the last run task.
pub fn context(ctx: &MenuContext, recents: &[String]) -> Context {
    let status = match ctx.fscripts {
        Some((t, g)) => Status {
            ok: true,
            text: format!("fscripts.md · {t} tasks · {g} groups"),
        },
        None => Status {
            ok: false,
            text: "no fscripts.md".into(),
        },
    };
    let last = recents.first().map(|r| parse_opt(r));
    let third = match last {
        Some((name, when)) if !name.is_empty() => {
            let mut v = vec![
                ("Last run: ".to_string(), Role::Muted),
                (format!("{RECENT_ICON} {name}"), Role::Warn),
            ];
            if !when.is_empty() {
                v.push((format!(" · {when}"), Role::Muted));
            }
            v
        }
        _ => vec![
            ("Last run: ".into(), Role::Muted),
            ("—".into(), Role::Muted),
        ],
    };
    Context {
        title: "fsr script runner".into(),
        version: ctx.version.clone(),
        status,
        project: ctx.project.clone(),
        path: ctx.path.clone(),
        third,
    }
}

fn labels() -> Labels {
    Labels {
        empty: "No tasks in this group".into(),
        ..Labels::default()
    }
}

/// The `fsr start` picker: a thin wrapper over [`Dashboard`].
pub struct TaskPicker {
    dash: Dashboard,
}

impl TaskPicker {
    /// A task dashboard over `parsed`. `recents` are `"name   ~   when"`
    /// options, newest first (`picker::recent_options`). Uses the detected
    /// theme and a copier that copies nothing.
    pub fn new(parsed: &Parsed, recents: &[String], ctx: &MenuContext) -> Self {
        let dash = Dashboard::new(groups(parsed, recents), context(ctx, recents), labels());
        Self { dash }
    }
    /// Use an explicit theme.
    pub fn with_theme(mut self, t: Theme) -> Self {
        self.dash = self.dash.with_theme(t);
        self
    }
    /// Use `c` for the `y` key.
    pub fn with_copier(mut self, c: Copier) -> Self {
        self.dash = self.dash.with_copier(c);
        self
    }
    /// Use `clock` for status-line times.
    pub fn with_clock(mut self, clock: fn() -> String) -> Self {
        self.dash = self.dash.with_clock(clock);
        self
    }
    /// Opened from the menu: Esc goes back (see [`Dashboard::with_back`]).
    pub fn with_back(mut self, back: bool) -> Self {
        self.dash = self.dash.with_back(back);
        self
    }
    /// The underlying dashboard (state inspection in tests).
    pub fn dashboard(&self) -> &Dashboard {
        &self.dash
    }
}

impl Picker for TaskPicker {
    type Out = String;
    fn handle(&mut self, input: Input, area: Rect) -> Option<Option<String>> {
        self.dash.handle(input, area)
    }
    fn render(&mut self, area: Rect, buf: &mut Buffer) {
        self.dash.render(area, buf);
    }
    fn screen_id(&self) -> u64 {
        self.dash.screen_id()
    }
    fn cancel(&self) -> super::nav::Cancel {
        self.dash.cancel()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keyword_icons_match_word_prefixes() {
        assert_eq!(keyword_icon("Build"), Some("🔨"));
        assert_eq!(keyword_icon("Development"), Some("💻"));
        assert_eq!(keyword_icon("Testing"), Some("🧪"));
        assert_eq!(keyword_icon("Website"), Some("🌐"));
        assert_eq!(keyword_icon("CI pipelines"), Some("🤖"));
        assert_eq!(keyword_icon("Specific"), None, "ci only as a whole word");
        assert_eq!(
            keyword_icon("Build and deploy"),
            Some("🔨"),
            "first rule wins"
        );
        assert_eq!(
            group_icons(["Misc", "Build", "Other", "x"]),
            ["📁", "🔨", "🧩", "🔧"]
        );
    }

    #[test]
    fn keyword_icons_match_whole_words_only() {
        assert_eq!(keyword_icon("Docker"), Some("🐳"));
        assert_eq!(keyword_icon("Docs"), Some("📚"));
        assert_eq!(keyword_icon("Circle"), None);
        assert_eq!(keyword_icon("Functions"), None);
        assert_eq!(keyword_icon("Database"), Some("💾"));
        let g = group_icons(["Circle", "Functions", "Docs", "Docker"]);
        assert_eq!(g, ["📁", "🧩", "📚", "🐳"]);
    }

    fn task(name: &str, desc: &str, env: Option<&str>) -> Task {
        Task {
            name: name.into(),
            description: desc.into(),
            script: format!("echo {name}-{}", env.unwrap_or("none")),
            lang: Some("bash".into()),
            env: env.map(Into::into),
            ..Task::default()
        }
    }

    #[test]
    fn duplicate_names_use_the_task_the_runner_runs() {
        let all = vec![
            task("deploy", "to staging", Some("staging")),
            task("deploy", "to production", Some("production")),
        ];
        // even when handed the second task, the entry is the first match
        let e = task_entry(&all[1], &all);
        assert_eq!(e.summary, "to staging");
        assert_eq!(e.detail, "to staging");
        assert_eq!(e.command, "fsr run deploy --env staging");
        assert_eq!(e.code.unwrap().1, "echo deploy-staging");
    }

    #[test]
    fn summary_is_one_clean_line_and_detail_keeps_backticks() {
        let all = vec![task(
            "t",
            "\u{1b}[1mRuns\u{1b}[0m   the `suite`\t now\nSecond `line` here",
            None,
        )];
        let e = task_entry(&all[0], &all);
        assert_eq!(e.summary, "Runs the suite now");
        assert!(!e.detail.contains('\u{1b}'), "{:?}", e.detail);
        assert!(e.detail.contains("`suite`") && e.detail.contains("`line`"));
        assert!(e.detail.starts_with("Runs"));
    }

    #[test]
    fn icons_are_single_codepoint_width_two() {
        use unicode_width::UnicodeWidthStr;
        let all = GROUP_ICONS.iter().map(|x| x.1).chain(DEFAULT_ICONS);
        for i in all {
            assert_eq!(i.chars().count(), 1, "{i}");
            assert_eq!(i.width(), 2, "{i}");
        }
    }

    #[test]
    fn parse_opt_splits() {
        assert_eq!(parse_opt("a   ~   b c"), ("a".into(), "b c".into()));
        assert_eq!(parse_opt(" a "), ("a".into(), String::new()));
    }
}
