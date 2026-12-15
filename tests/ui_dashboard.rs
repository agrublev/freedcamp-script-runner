//! The reusable `Dashboard` (SPEC §3, §8): every row of both key tables,
//! the help viewer and copy with a fake clipboard, over the synthetic data
//! set in `tests/common/dashboard.rs`. Layout, mouse, styles and fuzz are in
//! tests/ui_dashboard_layout.rs.
mod common;

use common::dashboard::*;
use common::*;
use fsr::ui::chrome::Severity;
use fsr::ui::dashboard::{Dashboard, Focus, Labels, Mode, bar_of, dashboard_keys, search_keys};
use fsr::ui::theme::Role;
use fsr::ui::{Input, Picker};
use std::cell::RefCell;
use std::rc::Rc;

// ---------- dashboard key table ----------

#[test]
fn up_down_wrap_in_the_focused_pane() {
    let mut p = d();
    assert_eq!(
        (p.focus(), p.group(), sel(&p)),
        (Focus::Right, 0, "build".into())
    );
    p.handle(Input::Char('2'), A);
    keys(&mut p, &[Input::Down, Input::Down]);
    assert_eq!(sel(&p), "build", "wraps past the end");
    p.handle(Input::Up, A);
    assert_eq!(sel(&p), "watch", "wraps past the start");
    p.handle(Input::ScrollDown, A);
    assert_eq!(sel(&p), "build", "wheel moves too");
    p.handle(Input::Left, A);
    assert_eq!(p.focus(), Focus::Left);
    p.handle(Input::Up, A);
    p.handle(Input::Up, A);
    assert_eq!(p.group(), 4, "left pane wraps");
    p.handle(Input::ScrollUp, A);
    assert_eq!(p.group(), 3);
}

#[test]
fn left_right_tab_and_enter_switch_panes() {
    let mut p = d();
    p.handle(Input::Left, A);
    assert_eq!(p.focus(), Focus::Left);
    p.handle(Input::Right, A);
    assert_eq!(p.focus(), Focus::Right);
    p.handle(Input::Tab, A);
    assert_eq!(p.focus(), Focus::Left);
    assert_eq!(p.handle(Input::Enter, A), None, "Enter on a group opens it");
    assert_eq!(p.focus(), Focus::Right);
    assert_eq!(p.handle(Input::Enter, A), Some(Some("build".into())));
}

#[test]
fn digits_select_a_group_and_focus_the_entries() {
    let mut p = d();
    p.handle(Input::Left, A);
    p.handle(Input::Char('3'), A);
    assert_eq!((p.group(), p.focus()), (2, Focus::Right));
    assert_eq!(p.handle(Input::Enter, A), Some(Some("test".into())));
    let mut p = d();
    p.handle(Input::Char('9'), A);
    assert_eq!(p.group(), 0, "no group 9");
    assert_eq!(p.status().severity, Severity::Warn);
}

#[test]
fn hotkeys_run_their_entry_from_any_group() {
    let mut p = d();
    assert_eq!(p.handle(Input::Char('w'), A), Some(Some("watch".into())));
    let mut p = d();
    p.handle(Input::Char('3'), A);
    assert_eq!(p.handle(Input::Char('b'), A), Some(Some("build".into())));
}

#[test]
fn unassigned_letter_shows_the_amber_hint_and_does_nothing() {
    let mut p = d();
    assert_eq!(p.handle(Input::Char('z'), A), None);
    assert_eq!(p.status().severity, Severity::Warn);
    assert_eq!(p.status().text, "No shortcut for \"z\" — press ? for help");
    assert_eq!(
        (p.mode(), p.group(), sel(&p)),
        (Mode::Dashboard, 0, "build".into())
    );
    let b = render(&mut p, 100, 30);
    let (x, y) = find(&b, "No shortcut").unwrap();
    assert_eq!(style_at(&b, x, y).fg, TC.color(Role::Warn));
}

#[test]
fn home_end_and_pages() {
    let mut p = d();
    p.handle(Input::Char('4'), A);
    p.handle(Input::End, A);
    assert_eq!(sel(&p), "job-29");
    p.handle(Input::Home, A);
    assert_eq!(sel(&p), "job-00");
    p.handle(Input::PageDown, A);
    let page = sel(&p);
    assert!(
        page.as_str() > "job-01" && page.as_str() < "job-29",
        "{page}"
    );
    p.handle(Input::PageUp, A);
    assert_eq!(sel(&p), "job-00", "pages clamp instead of wrapping");
}

#[test]
fn quit_keys_return_none() {
    for k in [Input::Char('q'), Input::Esc, Input::CtrlC] {
        assert_eq!(d().handle(k, A), Some(None));
    }
}

#[test]
fn ignored_inputs_change_nothing() {
    let mut p = d();
    for k in [Input::Backspace, Input::CtrlU, Input::Resize, Input::Other] {
        assert_eq!(p.handle(k, A), None);
    }
    assert_eq!(
        (p.mode(), p.focus(), sel(&p)),
        (Mode::Dashboard, Focus::Right, "build".into())
    );
}

#[test]
fn copy_uses_the_injected_clipboard() {
    let got = Rc::new(RefCell::new(Vec::new()));
    let sink = got.clone();
    let mut p = d().with_copier(Box::new(move |s: &str| {
        sink.borrow_mut().push(s.to_string());
        true
    }));
    p.handle(Input::Char('2'), A);
    p.handle(Input::Down, A);
    assert_eq!(p.handle(Input::Char('y'), A), None);
    assert_eq!(*got.borrow(), ["fsr run watch"]);
    assert_eq!(p.status().text, "✓ Copied: fsr run watch");
    assert_eq!(p.status().severity, Severity::Ok);
    let t = render_text(&mut p, 100, 30);
    assert!(t.contains("• 12:18:19  ✓ Copied: fsr run watch"));

    let mut fail = d().with_copier(Box::new(|_: &str| false));
    fail.handle(Input::Char('y'), A);
    assert_eq!(fail.status().severity, Severity::Err);
    let mut empty = d();
    empty.handle(Input::Char('5'), A);
    empty.handle(Input::Char('y'), A);
    assert_eq!(empty.status().text, "Nothing to copy");
}

#[test]
fn default_copier_never_touches_the_clipboard() {
    let mut p = d();
    p.handle(Input::Char('y'), A);
    assert_eq!(
        p.status().severity,
        Severity::Err,
        "default copier copies nothing"
    );
}

// ---------- search key table ----------

#[test]
fn slash_opens_search_over_every_group() {
    let mut p = d();
    p.handle(Input::Char('/'), A);
    assert_eq!(p.mode(), Mode::Search);
    assert_eq!(p.match_names().len(), 34);
    typ(&mut p, "wat");
    assert_eq!(p.match_names(), ["watch"]);
    assert_eq!(p.ghost(), "ch");
    let t = render_text(&mut p, 100, 30);
    assert!(t.contains("/ wat█ch"), "{t}");
    assert!(t.contains("1/34"));
    assert_eq!(p.handle(Input::Enter, A), Some(Some("watch".into())));
}

#[test]
fn search_ranks_substring_hits_before_fuzzy() {
    let mut p = d();
    p.handle(Input::Char('/'), A);
    typ(&mut p, "tst");
    assert_eq!(p.match_names()[0], "test", "fuzzy-only hit");
    p.handle(Input::CtrlU, A);
    typ(&mut p, "job-1");
    assert!(
        p.match_names()
            .iter()
            .take(10)
            .all(|n| n.starts_with("job-1"))
    );
}

#[test]
fn tab_completes_to_the_selected_name() {
    let mut p = d();
    typ(&mut p, "/");
    typ(&mut p, "job-2");
    p.handle(Input::Down, A);
    let want = sel(&p);
    p.handle(Input::Tab, A);
    assert_eq!(p.query(), want);
    assert_eq!(sel(&p), want, "selection kept");
}

#[test]
fn backspace_ctrl_u_and_esc() {
    let mut p = d();
    typ(&mut p, "/ab");
    p.handle(Input::Backspace, A);
    assert_eq!(p.query(), "a");
    p.handle(Input::CtrlU, A);
    assert_eq!((p.query(), p.mode()), ("", Mode::Search));
    p.handle(Input::Backspace, A);
    assert_eq!(p.mode(), Mode::Dashboard, "Backspace on empty leaves");
    typ(&mut p, "/x");
    assert_eq!(p.handle(Input::Esc, A), None);
    assert_eq!((p.mode(), p.query()), (Mode::Dashboard, ""));
    typ(&mut p, "/");
    assert_eq!(p.handle(Input::CtrlC, A), Some(None));
}

#[test]
fn letters_type_in_search_instead_of_running_hotkeys() {
    let mut p = d();
    typ(&mut p, "/wqy?");
    assert_eq!(p.query(), "wqy?");
    assert_eq!(p.mode(), Mode::Search);
}

#[test]
fn search_moves_and_pages() {
    let mut p = d();
    typ(&mut p, "/");
    p.handle(Input::Up, A);
    assert_eq!(sel(&p), "job-29", "wraps");
    p.handle(Input::ScrollDown, A);
    assert_eq!(sel(&p), "build");
    p.handle(Input::PageDown, A);
    assert_ne!(sel(&p), "build");
    p.handle(Input::PageUp, A);
    assert_eq!(sel(&p), "build");
}

#[test]
fn no_matches_message_and_enter_does_nothing() {
    let mut p = d();
    typ(&mut p, "/zzzzqqq");
    assert!(p.match_names().is_empty());
    assert_eq!(p.handle(Input::Enter, A), None);
    let b = render(&mut p, 100, 30);
    let (x, y) = find(&b, "No matches — Backspace to edit, Esc to leave search").unwrap();
    assert_eq!(style_at(&b, x, y).fg, TC.color(Role::Warn));
    assert!(text(&b).contains("0/34"));
}

#[test]
fn search_only_picker_cancels_on_esc_but_not_on_empty_backspace() {
    let mut p = d().search_only();
    assert_eq!(p.mode(), Mode::Search);
    assert_eq!(p.handle(Input::Esc, A), Some(None));
    let mut p = d().search_only();
    assert_eq!(p.handle(Input::Backspace, A), None);
    assert_eq!(p.mode(), Mode::Search);
    typ(&mut p, "a");
    assert_eq!(p.handle(Input::Backspace, A), None);
    assert_eq!(p.handle(Input::Backspace, A), None);
    assert_eq!(p.query(), "");
    let mut p = d().search_only();
    typ(&mut p, "test");
    assert_eq!(p.handle(Input::Enter, A), Some(Some("test".into())));
}

// ---------- help viewer ----------

#[test]
fn help_lists_every_key_of_both_tables_and_every_hotkey() {
    let p = d();
    let help = format!("{:?}", p.help_lines());
    for k in dashboard_keys(5, false, false)
        .iter()
        .chain(&search_keys(false, false))
    {
        assert!(help.contains(&format!("{:?}", k.key)), "{} missing", k.key);
        assert!(help.contains(&k.help));
    }
    assert!(help.contains("Key(\"b\""));
    assert!(help.contains("Key(\"w\""));
    // the shortcut bar comes from the same table
    let bar = bar_of(&dashboard_keys(5, false, false));
    assert!(bar.iter().all(|s| help.contains(&format!("{:?}", s.key))));
}

#[test]
fn help_scrolls_and_any_other_key_closes() {
    let mut p = d();
    p.handle(Input::Char('?'), A);
    assert_eq!(p.mode(), Mode::Help);
    let first = render_text(&mut p, 100, 30);
    p.handle(Input::PageDown, A);
    p.handle(Input::Down, A);
    let later = render_text(&mut p, 100, 30);
    assert_ne!(first, later);
    assert!(later.contains("↑"));
    p.handle(Input::ScrollUp, A);
    assert_eq!(p.mode(), Mode::Help);
    assert_eq!(
        p.handle(Input::Char('w'), A),
        None,
        "a hotkey only closes help"
    );
    assert_eq!(p.mode(), Mode::Dashboard);
    for k in [Input::Enter, Input::Esc, Input::Click { col: 50, row: 10 }] {
        p.handle(Input::Char('?'), A);
        assert_eq!(p.handle(k, A), None);
        assert_eq!(p.mode(), Mode::Dashboard);
    }
    p.handle(Input::Char('?'), A);
    assert_eq!(p.handle(Input::CtrlC, A), Some(None));
}

#[test]
fn skip_search_groups_are_left_out_of_search_and_its_total() {
    let mut g = groups();
    g[0].skip_search = true; // Recent holds a second "build"
    let mut p = Dashboard::new(g, ctx(), Labels::default()).with_theme(TC);
    keys(&mut p, &[Input::Char('/')]);
    let all = p.matches().len();
    typ(&mut p, "build");
    let n = p.match_names();
    assert_eq!(n.iter().filter(|x| *x == "build").count(), 1, "{n:?}");
    assert_eq!(all, 34 - 1);
}

#[test]
fn letter_help_only_when_some_entry_has_a_hotkey() {
    use fsr::ui::dashboard::HelpLine;
    let has = |p: &Dashboard| {
        p.help_lines()
            .iter()
            .any(|l| matches!(l, HelpLine::Key(k, _) if k == "letter"))
    };
    assert!(has(&d()));
    let mut g = groups();
    g.iter_mut()
        .flat_map(|g| g.items.iter_mut())
        .for_each(|e| e.hotkey = None);
    assert!(!has(&Dashboard::new(g, ctx(), Labels::default())));
}

#[test]
fn status_line_hints_at_search_and_restores_the_welcome_line() {
    let mut p = d();
    let welcome = p.status().text.clone();
    typ(&mut p, "/");
    assert_eq!(
        p.status().text,
        "Search: type to filter · Tab completes · Esc leaves search"
    );
    assert!(render_text(&mut p, 100, 30).contains("Search: type to filter"));
    p.handle(Input::Esc, A);
    assert_eq!(p.status().text, welcome);
    typ(&mut p, "/");
    p.handle(Input::Backspace, A);
    assert_eq!(p.status().text, welcome, "empty Backspace leaves too");
    // a newer feedback message is kept
    typ(&mut p, "z");
    let warn = p.status().text.clone();
    assert!(warn.contains("No shortcut"));
    typ(&mut p, "/");
    p.handle(Input::Esc, A);
    assert_eq!(p.status().text, welcome);
}

/// All cells of the selected row from `x0` to `x1` share one fg/bg and are reversed.
fn assert_solid_bar(b: &ratatui::buffer::Buffer, y: u16, x0: u16, x1: u16, what: &str) {
    let first = style_at(b, x0, y);
    for x in x0..=x1 {
        // the hidden second cell of a wide symbol is not drawn by terminals
        if x > x0 && unicode_width::UnicodeWidthStr::width(b[(x - 1, y)].symbol()) == 2 {
            continue;
        }
        let s = style_at(b, x, y);
        assert_eq!((s.fg, s.bg), (first.fg, first.bg), "{what}: cell {x}");
        assert!(
            s.add_modifier.contains(ratatui::style::Modifier::REVERSED),
            "{what}: cell {x} not reversed"
        );
    }
}

#[test]
fn selected_row_is_one_solid_bar_at_16_colours_and_none() {
    use fsr::ui::theme::{ColorLevel, Theme};
    for level in [ColorLevel::Ansi16, ColorLevel::None] {
        let th = Theme::new(level);
        // right pane
        let mut p = dash(th);
        let b = render(&mut p, 100, 30);
        let (x, y) = find(&b, "▸ build").expect("right selection");
        assert_solid_bar(&b, y, x, 97, &format!("{level:?} right"));
        // left pane
        let mut p = dash(th);
        p.handle(Input::Left, A);
        let b = render(&mut p, 100, 30);
        let (x, y) = find(&b, "▸ 1").expect("left selection");
        assert_solid_bar(&b, y, x, 25, &format!("{level:?} left"));
        // search results
        let mut p = dash(th);
        typ(&mut p, "/job");
        let b = render(&mut p, 100, 30);
        let (x, y) = find(&b, "▸ ").expect("search selection");
        assert_solid_bar(&b, y, x, 97, &format!("{level:?} search"));
    }
}

#[test]
fn left_pane_titles_are_tinted_unless_selected() {
    let mut p = d();
    p.handle(Input::Char('2'), A);
    let b = render(&mut p, 100, 30);
    let (x, y) = find(&b, "Testing").unwrap();
    assert_eq!(style_at(&b, x, y).fg, TC.icon_tint(2).fg, "cycle tint");
    let (x, y) = find(&b, "Recent").unwrap();
    assert_eq!(style_at(&b, x, y).fg, TC.color(Role::Warn), "Recent amber");
    let (x, y) = find(&b, "Testing").unwrap();
    assert_eq!(
        style_at(&b, x, y).bg,
        Some(ratatui::style::Color::Reset),
        "unselected: no band"
    );
    p.handle(Input::Left, A);
    let b = render(&mut p, 100, 30);
    let (x, y) = find(&b, "Build").unwrap();
    assert_eq!(
        style_at(&b, x, y).fg,
        TC.color(Role::Text),
        "selected keeps its style"
    );
}
