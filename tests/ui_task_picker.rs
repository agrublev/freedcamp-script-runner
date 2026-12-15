//! `fsr start` on the dashboard (SPEC §1, §5, §8): groups from fscripts.md,
//! Recent first, returned task names, commands with --env, snapshots,
//! geometry and fuzz.
mod common;

use common::*;
use fsr::parse::{Category, Parsed, Task};
use fsr::ui::dashboard::{Focus, Mode};
use fsr::ui::menu::MenuContext;
use fsr::ui::task_picker::{TaskPicker, command_for, groups};
use fsr::ui::theme::{ColorLevel, Theme};
use fsr::ui::{Input, Picker};
use ratatui::layout::Rect;
use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;

const TC: Theme = Theme::new(ColorLevel::TrueColor);
const A: Rect = Rect::new(0, 0, 100, 30);

fn clock() -> String {
    "12:18:19".into()
}

fn parsed() -> Parsed {
    let md = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/ui_snapshots/fscripts.md"),
    )
    .unwrap();
    fsr::parse::parse(fsr::parse::strip_toc(&md))
}

fn recents() -> Vec<String> {
    vec![
        "build   ~   Today at 10:49 PM".into(),
        "test   ~   Today at 9:12 AM".into(),
    ]
}

fn ctx() -> MenuContext {
    MenuContext {
        project: "freedcamp-script-runner".into(),
        path: "~/DEVELOPMENT/freedcamp-script-runner".into(),
        version: "7.7.12".into(),
        fscripts: Some((19, 5)),
    }
}

fn picker_over(p: &Parsed, r: &[String]) -> TaskPicker {
    TaskPicker::new(p, r, &ctx())
        .with_theme(TC)
        .with_clock(clock)
}

fn picker() -> TaskPicker {
    picker_over(&parsed(), &recents())
}

fn press(p: &mut TaskPicker, keys: &[Input]) -> Option<Option<String>> {
    keys.iter().fold(None, |_, k| p.handle(k.clone(), A))
}

fn typ(p: &mut TaskPicker, s: &str) {
    for c in s.chars() {
        assert_eq!(p.handle(Input::Char(c), A), None);
    }
}

fn task(name: &str, desc: &str, env: Option<&str>) -> Task {
    Task {
        name: name.into(),
        description: desc.into(),
        script: format!("echo {name}"),
        lang: Some("bash".into()),
        env: env.map(Into::into),
        ..Task::default()
    }
}

fn parsed_of(cats: Vec<(&str, Vec<Task>)>) -> Parsed {
    let categories: Vec<Category> = cats
        .into_iter()
        .map(|(n, tasks)| Category {
            name: n.into(),
            tasks,
            ..Category::default()
        })
        .collect();
    let all_tasks = categories.iter().flat_map(|c| c.tasks.clone()).collect();
    Parsed {
        categories,
        all_tasks,
    }
}

#[test]
fn groups_are_recent_then_categories_with_keyword_icons() {
    let g = groups(&parsed(), &recents());
    let heads: Vec<_> = g
        .iter()
        .map(|g| (g.icon.as_str(), g.title.as_str()))
        .collect();
    assert_eq!(
        heads,
        [
            ("★", "Recent"),
            ("🎉", "Fun"),
            ("🔨", "Build"),
            ("💻", "Development"),
            ("📦", "Release"),
            ("🧪", "Testing"),
        ]
    );
    let b = &g[2].items[0];
    assert_eq!(b.name, "build");
    assert!(
        b.summary.starts_with("Wipes dist/"),
        "backticks stripped: {}",
        b.summary
    );
    assert!(
        b.detail.contains("`dist/`"),
        "detail keeps them: {}",
        b.detail
    );
    assert!(!b.summary.contains('\n'));
    assert_eq!(b.command, "fsr run build");
    assert_eq!(
        b.code,
        Some(("bash".into(), "bun scripts/bun.build.mjs".into()))
    );
    assert_eq!(b.hotkey, None, "tasks have no per-item hotkeys");
    assert!(g.iter().flat_map(|g| &g.items).all(|e| e.hotkey.is_none()));
    let recent: Vec<_> = g[0].items.iter().map(|e| (&*e.name, &*e.meta)).collect();
    assert_eq!(
        recent,
        [("build", "Today at 10:49 PM"), ("test", "Today at 9:12 AM")],
        "recents keep their order (newest first)"
    );
    assert_eq!(g[0].items[0].detail, g[2].items[0].detail);
}

#[test]
fn no_recent_group_without_recents_and_root_tasks_get_a_group() {
    let p = parsed_of(vec![("", vec![task("lonely", "", None)]), ("Misc", vec![])]);
    let g = groups(&p, &[]);
    let t: Vec<_> = g
        .iter()
        .map(|g| (g.icon.as_str(), g.title.as_str()))
        .collect();
    assert_eq!(t, [("📁", "Tasks"), ("🧩", "Misc")]);
    assert_eq!(g[0].items[0].summary, "");
    let mut tp = picker_over(&p, &[]);
    assert_eq!(press(&mut tp, &[Input::Enter]), Some(Some("lonely".into())));
}

#[test]
fn stale_recent_still_shows_and_runs() {
    let r = vec!["gone   ~   Yesterday at 1:00 PM".to_string()];
    let g = groups(&parsed(), &r);
    assert_eq!(g[0].items[0].name, "gone");
    assert_eq!(g[0].items[0].code, None);
    let mut p = picker_over(&parsed(), &r);
    assert_eq!(press(&mut p, &[Input::Enter]), Some(Some("gone".into())));
}

#[test]
fn env_tasks_get_the_env_flag_the_runner_would_use() {
    let all = vec![
        task("deploy", "", Some("prod")),
        task("deploy", "", Some("staging")),
        task("plain", "", None),
        task("both", "", None),
        task("both", "", Some("prod")),
    ];
    assert_eq!(command_for("deploy", &all), "fsr run deploy --env prod");
    assert_eq!(command_for("plain", &all), "fsr run plain");
    assert_eq!(
        command_for("both", &all),
        "fsr run both",
        "runner picks the first"
    );
    assert_eq!(command_for("missing", &all), "fsr run missing");
    // fscripts.md fixture: "env:test" is a task name, not an env section
    let g = groups(&parsed(), &[]);
    assert_eq!(g[0].items[1].command, "fsr run env:test");
}

#[test]
fn enter_returns_the_task_from_each_pane_state() {
    // fresh: right pane on Recent → first recent
    assert_eq!(
        press(&mut picker(), &[Input::Enter]),
        Some(Some("build".into()))
    );
    // digit selects a group and focuses the right pane
    let mut p = picker();
    press(&mut p, &[Input::Char('3'), Input::Down]);
    assert_eq!(p.dashboard().focus(), Focus::Right);
    assert_eq!(
        press(&mut p, &[Input::Enter]),
        Some(Some("build:ui".into()))
    );
    // left pane: Enter focuses the list, a second Enter runs
    let mut p = picker();
    press(&mut p, &[Input::Left, Input::Down, Input::Down]);
    assert_eq!(p.dashboard().group(), 2);
    assert_eq!(press(&mut p, &[Input::Enter]), None);
    assert_eq!(p.dashboard().focus(), Focus::Right);
    assert_eq!(
        press(&mut p, &[Input::End, Input::Enter]),
        Some(Some("watch".into()))
    );
    // Home/End and wrap
    let mut p = picker();
    let r = press(&mut p, &[Input::Char('6'), Input::Up, Input::Enter]);
    assert_eq!(r, Some(Some("test:coverage:open".into())));
}

#[test]
fn digits_select_groups_and_out_of_range_warns() {
    let mut p = picker();
    for (d, title) in [('1', "Recent"), ('4', "Development"), ('6', "Testing")] {
        press(&mut p, &[Input::Char(d)]);
        assert_eq!(p.dashboard().groups()[p.dashboard().group()].title, title);
    }
    press(&mut p, &[Input::Char('9')]);
    assert!(p.dashboard().status().text.contains("No group 9"));
    assert_eq!(p.dashboard().group(), 5);
}

#[test]
fn letters_are_not_shortcuts_for_tasks() {
    let mut p = picker();
    assert_eq!(press(&mut p, &[Input::Char('b')]), None);
    assert!(
        p.dashboard()
            .status()
            .text
            .contains("No shortcut for \"b\"")
    );
    let help = p.dashboard().help_lines();
    let has_letter = help
        .iter()
        .any(|l| matches!(l, fsr::ui::dashboard::HelpLine::Key(k, _) if k == "letter"));
    assert!(!has_letter, "no [letter] help without hotkeys");
}

#[test]
fn search_finds_a_task_in_another_group_without_recent_duplicates() {
    let mut p = picker();
    press(&mut p, &[Input::Char('/')]);
    typ(&mut p, "coverage:o");
    assert_eq!(p.dashboard().match_names()[0], "test:coverage:open");
    assert_eq!(
        press(&mut p, &[Input::Enter]),
        Some(Some("test:coverage:open".into()))
    );
    let mut p = picker();
    press(&mut p, &[Input::Char('/')]);
    typ(&mut p, "build");
    let n = p.dashboard().match_names();
    assert_eq!(n.iter().filter(|x| *x == "build").count(), 1, "{n:?}");
    // every task is searchable
    let mut p = picker();
    press(&mut p, &[Input::Char('/')]);
    assert_eq!(p.dashboard().matches().len(), parsed().all_tasks.len());
}

#[test]
fn header_and_footer_show_last_run_and_command() {
    let t = render_text(&mut picker(), 100, 30);
    assert!(t.contains("Last run: ★ build · Today at 10:49 PM"), "{t}");
    assert!(t.contains("● fscripts.md · 19 tasks · 5 groups"));
    assert!(t.contains("GROUPS [1-6]") && t.contains("TASKS [→ / Enter]"));
    assert!(t.contains("$ fsr run build"));
    let t = render_text(&mut picker_over(&parsed(), &[]), 100, 30);
    assert!(t.contains("Last run: —"));
    assert!(!t.contains("Recent"));
}

#[test]
fn copy_uses_the_injected_copier() {
    let got = Rc::new(RefCell::new(Vec::<String>::new()));
    let g = got.clone();
    let mut p = picker().with_copier(Box::new(move |s| {
        g.borrow_mut().push(s.into());
        true
    }));
    press(&mut p, &[Input::Char('5'), Input::Char('y')]);
    assert_eq!(*got.borrow(), ["fsr run release"]);
    assert!(
        p.dashboard()
            .status()
            .text
            .contains("✓ Copied: fsr run release")
    );
}

#[test]
fn click_selects_a_group_then_runs_a_task() {
    let mut p = picker();
    let b = render(&mut p, 100, 30);
    let (x, y) = find(&b, "Release").unwrap();
    assert_eq!(p.handle(Input::Click { col: x, row: y }, A), None);
    let b = render(&mut p, 100, 30);
    let (x, y) = find(&b, "release:publish").unwrap();
    assert_eq!(
        p.handle(Input::Click { col: x, row: y }, A),
        Some(Some("release:publish".into()))
    );
}

#[test]
fn quit_keys_return_none() {
    for k in [Input::Esc, Input::Char('q'), Input::CtrlC] {
        assert_eq!(press(&mut picker(), &[k]), Some(None));
    }
    let mut p = picker();
    press(&mut p, &[Input::Char('/')]);
    assert_eq!(press(&mut p, &[Input::Esc]), None, "Esc leaves search");
    assert_eq!(p.dashboard().mode(), Mode::Dashboard);
}

#[test]
fn snapshots_100x30_and_80x24() {
    let shots: [(&str, Vec<Input>); 6] = [
        ("start", vec![]),
        ("start_left_focus", vec![Input::Char('3'), Input::Left]),
        ("start_right_focus", vec![Input::Char('3'), Input::Down]),
        (
            "start_search",
            vec![Input::Char('/'), Input::Char('t'), Input::Char('e')],
        ),
        (
            "start_search_no_match",
            vec![Input::Char('/'), Input::Char('#'), Input::Char('#')],
        ),
        ("start_help", vec![Input::Char('?')]),
    ];
    for (name, keys) in shots {
        for (w, h) in [(100, 30), (80, 24)] {
            let mut p = picker();
            for k in &keys {
                p.handle(k.clone(), Rect::new(0, 0, w, h));
            }
            assert_snapshot(&format!("{name}_{w}x{h}"), &render_text(&mut p, w, h));
        }
    }
    assert_snapshot("start_compact_60x20", &render_text(&mut picker(), 60, 20));
}

/// Odd data: a 40-character name, no descriptions, emoji, empty groups,
/// more than 9 groups.
fn odd() -> Parsed {
    let long = "a-very-long-task-name-of-forty-chars-xyz";
    assert_eq!(long.len(), 40);
    let mut cats = vec![
        (
            "Emoji 🚀 group",
            vec![
                task(long, "", None),
                task("deploy 🚀 now", "Ships 🚢 it", None),
            ],
        ),
        ("Empty", vec![]),
        ("Docker", vec![task("up", "", None)]),
    ];
    for i in 0..10 {
        cats.push(("Extra", vec![task(&format!("t{i}"), "", Some("prod"))]));
    }
    parsed_of(cats)
}

#[test]
fn geometry_holds_for_real_and_odd_data() {
    let r = vec![format!(
        "{}   ~   Today",
        "a-very-long-task-name-of-forty-chars-xyz"
    )];
    let sets = [
        (parsed(), recents()),
        (odd(), r),
        (Parsed::default(), vec![]),
    ];
    for (p, r) in &sets {
        for theme in [TC, Theme::new(ColorLevel::None)] {
            for keys in [
                vec![],
                vec![Input::Left],
                vec![Input::Char('/')],
                vec![Input::Char('?')],
            ] {
                let mut tp = TaskPicker::new(p, r, &ctx()).with_theme(theme);
                press(&mut tp, &keys);
                for (w, h) in sweep_sizes() {
                    assert_geometry_or_too_small(&render(&mut tp, w, h));
                }
            }
        }
    }
}

#[test]
fn no_panic_fuzz_at_every_size() {
    let inputs = [
        Input::Down,
        Input::Left,
        Input::Char('9'),
        Input::PageDown,
        Input::End,
        Input::Char('/'),
        Input::Char('a'),
        Input::Tab,
        Input::Backspace,
        Input::Esc,
        Input::Char('?'),
        Input::Click { col: 5, row: 9 },
    ];
    for p in [odd(), Parsed::default(), parsed_of(vec![("Empty", vec![])])] {
        for w in [1, 2, 10, 29, 30, 50, 81, 82, 120, 200] {
            for h in [1, 2, 7, 8, 12, 23, 24, 60] {
                let area = Rect::new(0, 0, w, h);
                let mut tp = TaskPicker::new(&p, &[], &ctx()).with_theme(TC);
                for k in &inputs {
                    if tp.handle(k.clone(), area).is_some() {
                        break;
                    }
                    render(&mut tp, w, h);
                }
            }
        }
    }
}

#[test]
fn more_than_nine_groups_and_zero_groups() {
    let mut p = picker_over(&odd(), &[]);
    assert_eq!(p.dashboard().groups().len(), 13);
    assert!(
        p.dashboard()
            .groups()
            .iter()
            .any(|g| (g.icon.as_str(), g.title.as_str()) == ("🐳", "Docker"))
    );
    let t = render_text(&mut p, 100, 30);
    assert!(t.contains("GROUPS [1-9]"));
    assert!(t.contains("· "), "groups after 9 show ·");
    let mut z = picker_over(&Parsed::default(), &[]);
    assert_eq!(press(&mut z, &[Input::Enter]), None);
    assert!(render_text(&mut z, 100, 30).contains("No tasks"));
}
