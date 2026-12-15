//! A synthetic task-like data set for the dashboard tests.

use fsr::ui::chrome::Status;
use fsr::ui::dashboard::{Context, Dashboard, Entry, Group, Labels};
use fsr::ui::theme::{ColorLevel, Role, Theme};
use fsr::ui::{Input, Picker};
use ratatui::layout::Rect;

pub const TC: Theme = Theme::new(ColorLevel::TrueColor);
pub const NONE: Theme = Theme::new(ColorLevel::None);
pub const A: Rect = Rect::new(0, 0, 100, 30);

pub fn clock() -> String {
    "12:18:19".into()
}

pub fn task(name: &str, summary: &str) -> Entry {
    Entry::new(name)
        .summary(summary)
        .detail(format!("{summary}. A longer description of {name}."))
        .command(format!("fsr run {name}"))
        .code("bash", format!("echo {name}\necho done"))
}

pub fn groups() -> Vec<Group> {
    let mut recent = Group::new(
        "★",
        "Recent",
        vec![task("build", "Compiles the release binary").meta("Today at 10:49 PM")],
    );
    recent.tint = Some(Role::Warn);
    let many = (0..30)
        .map(|i| task(&format!("job-{i:02}"), &format!("job number {i}")))
        .collect();
    vec![
        recent,
        Group::new(
            "🔨",
            "Build",
            vec![
                task("build", "Compiles the release binary").hotkey('b'),
                task("watch", "Rebuilds on change").hotkey('w'),
            ],
        ),
        Group::new("🧪", "Testing", vec![task("test", "Runs the suite")]),
        Group::new("📁", "Many", many),
        Group::new("📌", "Empty", vec![]),
    ]
}

pub fn ctx() -> Context {
    Context {
        title: "fsr script runner".into(),
        version: "7.7.12".into(),
        status: Status {
            ok: true,
            text: "fscripts.md · 34 tasks · 5 groups".into(),
        },
        project: "demo".into(),
        path: "~/demo".into(),
        third: vec![
            ("Last run: ".into(), Role::Muted),
            ("★ build".into(), Role::Warn),
        ],
    }
}

pub fn dash(theme: Theme) -> Dashboard {
    Dashboard::new(groups(), ctx(), Labels::default())
        .with_theme(theme)
        .with_clock(clock)
}

pub fn d() -> Dashboard {
    dash(TC)
}

pub fn keys(p: &mut Dashboard, inputs: &[Input]) -> Option<Option<String>> {
    let mut last = None;
    for i in inputs {
        last = p.handle(i.clone(), A);
    }
    last
}

pub fn typ(p: &mut Dashboard, s: &str) {
    for c in s.chars() {
        assert_eq!(p.handle(Input::Char(c), A), None);
    }
}

pub fn sel(p: &Dashboard) -> String {
    p.selected().map(|e| e.name.clone()).unwrap_or_default()
}
