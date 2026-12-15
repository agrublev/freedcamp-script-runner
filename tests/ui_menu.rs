//! The bare `fsr` menu on the dashboard (SPEC §5, §8): categories, hotkeys,
//! returned names, header context, snapshots and geometry with its emoji.
mod common;

use common::*;
use fsr::ui::dashboard::{Mode, RESERVED, hotkey_allowed};
use fsr::ui::menu::{CATEGORIES, MENU, Menu, MenuContext, MenuItem, categories, default_items};
use fsr::ui::theme::{ColorLevel, Theme};
use fsr::ui::{Input, Picker};
use ratatui::layout::Rect;
use std::cell::RefCell;
use std::rc::Rc;
use unicode_width::UnicodeWidthStr;

const TC: Theme = Theme::new(ColorLevel::TrueColor);
const A: Rect = Rect::new(0, 0, 100, 30);

fn clock() -> String {
    "12:18:19".into()
}

fn ctx() -> MenuContext {
    MenuContext {
        project: "freedcamp-script-runner".into(),
        path: "~/DEVELOPMENT/freedcamp-script-runner".into(),
        version: "7.7.12".into(),
        fscripts: Some((13, 6)),
    }
}

fn items() -> Vec<MenuItem> {
    let mut v = default_items();
    v.push(MenuItem {
        name: "plugin:deployment".into(),
        message: "Deploy your application to various environments".into(),
    });
    v
}

fn menu() -> Menu {
    Menu::new(items(), &ctx()).with_theme(TC).with_clock(clock)
}

fn press(m: &mut Menu, keys: &[Input]) -> Option<Option<String>> {
    let mut last = None;
    for k in keys {
        last = m.handle(k.clone(), A);
    }
    last
}

#[test]
fn enter_returns_the_same_names_as_before() {
    assert_eq!(
        press(&mut menu(), &[Input::Enter]),
        Some(Some("start".into()))
    );
    let r = press(&mut menu(), &[Input::Char('4'), Input::Enter]);
    assert_eq!(r, Some(Some("plugin:deployment".into())));
    let r = press(&mut menu(), &[Input::Char('3'), Input::End, Input::Enter]);
    assert_eq!(r, Some(Some("greet".into())));
    assert_eq!(press(&mut menu(), &[Input::Esc]), Some(None));
}

#[test]
fn every_built_in_command_is_reachable_and_returns_its_name() {
    let mut seen = Vec::new();
    for (g, cat) in CATEGORIES.iter().enumerate() {
        for i in 0..cat.2.len() {
            let mut m = menu();
            let mut keys = vec![Input::Char((b'1' + g as u8) as char)];
            keys.extend(std::iter::repeat_n(Input::Down, i));
            keys.push(Input::Enter);
            let Some(Some(name)) = press(&mut m, &keys) else {
                panic!("no result for {g}/{i}")
            };
            seen.push(name);
        }
    }
    seen.sort();
    let mut want: Vec<String> = MENU.iter().map(|(n, _)| n.to_string()).collect();
    want.sort();
    assert_eq!(seen, want);
}

#[test]
fn every_hotkey_runs_its_command() {
    for (_, _, cmds) in CATEGORIES {
        for (name, key, _) in cmds {
            assert_eq!(
                press(&mut menu(), &[Input::Char(*key)]),
                Some(Some(name.to_string())),
                "hotkey {key}"
            );
        }
    }
}

#[test]
fn no_hotkey_is_reserved_a_digit_or_duplicated() {
    let mut keys: Vec<char> = CATEGORIES
        .iter()
        .flat_map(|c| c.2.iter().map(|k| k.1))
        .collect();
    for k in &keys {
        assert!(
            hotkey_allowed(*k),
            "{k} is reserved ({RESERVED:?}) or a digit"
        );
    }
    let n = keys.len();
    keys.sort();
    keys.dedup();
    assert_eq!(keys.len(), n, "duplicate hotkey");
    // and the dashboard keeps all of them
    let m = menu();
    let kept = m
        .dashboard()
        .groups()
        .iter()
        .flat_map(|g| &g.items)
        .filter(|e| e.hotkey.is_some())
        .count();
    assert_eq!(kept, MENU.len());
}

#[test]
fn icons_are_single_codepoint_width_two_emoji() {
    let mut icons: Vec<&str> = CATEGORIES.iter().map(|c| c.0).collect();
    icons.extend(CATEGORIES.iter().flat_map(|c| c.2.iter().map(|k| k.2)));
    icons.extend([
        fsr::ui::menu::PLUGINS_ICON,
        fsr::ui::menu::PLUGIN_ITEM_ICON,
        fsr::ui::menu::OTHER_ICON,
    ]);
    for i in icons {
        assert_eq!(i.chars().count(), 1, "{i} is one codepoint");
        assert_eq!(i.width(), 2, "{i} is width 2");
    }
}

#[test]
fn plugins_category_only_when_there_are_plugins() {
    assert_eq!(categories(&default_items()).len(), 3);
    let g = categories(&items());
    assert_eq!(g[3].title, "Plugins");
    let t = render_text(
        &mut Menu::new(default_items(), &ctx()).with_theme(TC),
        100,
        30,
    );
    assert!(t.contains("CATEGORIES [1-3]") && !t.contains("Plugins"));
}

#[test]
fn search_finds_plugin_items_and_tab_completes() {
    let mut m = menu();
    press(&mut m, &[Input::Char('/')]);
    for c in "deploy".chars() {
        m.handle(Input::Char(c), A);
    }
    assert_eq!(m.dashboard().match_names()[0], "plugin:deployment");
    assert_eq!(
        m.handle(Input::Enter, A),
        Some(Some("plugin:deployment".into()))
    );
    let mut m = menu();
    press(
        &mut m,
        &[
            Input::Char('/'),
            Input::Char('e'),
            Input::Char('n'),
            Input::Char('c'),
        ],
    );
    m.handle(Input::Tab, A);
    assert_eq!(m.dashboard().query(), "encryption");
}

#[test]
fn copy_puts_the_fsr_command_on_a_fake_clipboard() {
    let got = Rc::new(RefCell::new(Vec::new()));
    let sink = got.clone();
    let mut m = menu().with_copier(Box::new(move |s: &str| {
        sink.borrow_mut().push(s.to_string());
        true
    }));
    press(&mut m, &[Input::Char('3'), Input::Down, Input::Char('y')]);
    press(&mut m, &[Input::Char('4'), Input::Char('y')]);
    assert_eq!(*got.borrow(), ["fsr doctor", "fsr plugin deployment"]);
    assert!(render_text(&mut m, 100, 30).contains("✓ Copied: fsr plugin deployment"));
}

/// `run`, `run-s` and `run-p` need arguments, so they did nothing when picked
/// from the menu: they are CLI-only.
#[test]
fn menu_lists_no_commands_that_need_arguments() {
    for name in ["run", "run-s", "run-p"] {
        assert!(MENU.iter().all(|(n, _)| *n != name), "{name} is in MENU");
        let listed = CATEGORIES
            .iter()
            .any(|c| c.2.iter().any(|(n, _, _)| *n == name));
        assert!(!listed, "{name} is in a category");
    }
}

#[test]
fn click_runs_the_command_under_the_mouse() {
    let mut m = menu();
    let b = render(&mut m, 100, 30);
    let (x, y) = find(&b, "Choose a script from package.json").unwrap();
    assert_eq!(
        m.handle(Input::Click { col: x, row: y }, A),
        Some(Some("scripts".into()))
    );
    let mut m = menu();
    let b = render(&mut m, 100, 30);
    let (x, y) = find(&b, "Tools").unwrap();
    assert_eq!(m.handle(Input::Click { col: x, row: y }, A), None);
    let b = render(&mut m, 100, 30);
    let (x, y) = find(&b, "check system health").unwrap();
    assert_eq!(
        m.handle(Input::Click { col: x, row: y }, A),
        Some(Some("doctor".into()))
    );
}

#[test]
fn header_shows_project_version_and_fscripts_status() {
    let t = render_text(&mut menu(), 100, 30);
    assert!(t.contains("◉ FSR SCRIPT RUNNER · v7.7.12"));
    assert!(t.contains("● fscripts.md · 13 tasks · 6 groups"));
    assert!(
        t.contains("Project: ◉ freedcamp-script-runner  ~/DEVELOPMENT/freedcamp-script-runner")
    );
    assert!(t.contains("Tip: fsr run <task> runs a task directly"));
    let none = MenuContext {
        fscripts: None,
        ..ctx()
    };
    let mut m = Menu::new(default_items(), &none).with_theme(TC);
    let b = render(&mut m, 100, 30);
    let (x, y) = find(&b, "● no fscripts.md").unwrap();
    assert_eq!(style_at(&b, x, y).fg, TC.color(fsr::ui::theme::Role::Err));
    assert_eq!(press(&mut m, &[Input::Enter]), Some(Some("start".into())));
}

#[test]
fn snapshots_100x30_and_80x24() {
    let shots: [(&str, Vec<Input>); 6] = [
        ("menu", vec![]),
        ("menu_left_focus", vec![Input::Char('3'), Input::Left]),
        (
            "menu_search",
            vec![Input::Char('/'), Input::Char('r'), Input::Char('u')],
        ),
        (
            "menu_search_no_match",
            vec![Input::Char('/'), Input::Char('#'), Input::Char('#')],
        ),
        ("menu_help", vec![Input::Char('?')]),
        ("menu_no_shortcut", vec![Input::Char('z')]),
    ];
    for (name, keys) in shots {
        for (w, h) in [(100, 30), (80, 24)] {
            let mut m = menu();
            for k in &keys {
                m.handle(k.clone(), Rect::new(0, 0, w, h));
            }
            assert_snapshot(&format!("{name}_{w}x{h}"), &render_text(&mut m, w, h));
        }
    }
    let mut m = menu();
    assert_snapshot("menu_compact_60x20", &render_text(&mut m, 60, 20));
}

#[test]
fn geometry_holds_with_emoji_at_every_size() {
    for theme in [TC, Theme::new(ColorLevel::None)] {
        for keys in [vec![], vec![Input::Char('/')], vec![Input::Char('?')]] {
            let mut m = Menu::new(items(), &ctx()).with_theme(theme);
            press(&mut m, &keys);
            for (w, h) in sweep_sizes() {
                assert_geometry_or_too_small(&render(&mut m, w, h));
            }
        }
    }
}

#[test]
fn modes_switch_and_return() {
    let mut m = menu();
    press(&mut m, &[Input::Char('/')]);
    assert_eq!(m.dashboard().mode(), Mode::Search);
    press(&mut m, &[Input::Esc, Input::Char('?')]);
    assert_eq!(m.dashboard().mode(), Mode::Help);
    press(&mut m, &[Input::Char('x')]);
    assert_eq!(m.dashboard().mode(), Mode::Dashboard);
}

#[test]
fn search_results_show_each_commands_own_icon() {
    let mut m = menu();
    press(&mut m, &[Input::Char('/')]);
    let t = render_text(&mut m, 100, 30);
    assert!(t.contains("▸ 🎬 start"), "{t}");
    assert!(t.contains("📋 list"), "{t}");
    for c in "plugin:dep".chars() {
        press(&mut m, &[Input::Char(c)]);
    }
    let t = render_text(&mut m, 100, 30);
    assert!(t.contains("▸ 🔌 plugin:deployment"), "{t}");
}

#[test]
fn bar_keeps_help_and_quit_when_narrow() {
    let mut m = menu();
    let t = render_text(&mut m, 40, 12);
    assert!(t.contains("[?] Help"), "Help is kept before Group: {t}");
    assert!(!t.contains("[y] Copy"), "{t}");
}
