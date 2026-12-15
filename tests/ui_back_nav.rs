//! Back navigation (Esc on a screen opened from the bare `fsr` menu): how
//! each picker reports its cancel kind, the `[Esc] Back` texts, and menu
//! preselection. The end-to-end runs are in tests/rust_back_nav.rs.
mod common;

use common::dashboard::*;
use common::*;
use fsr::ui::autocomplete::{AcItem, AutoComplete};
use fsr::ui::dashboard::{Focus, Mode, bar_of, dashboard_keys, search_keys};
use fsr::ui::menu::{Menu, MenuContext, default_items};
use fsr::ui::nav::Cancel;
use fsr::ui::{Input, Picker};

// ---------- cancel kinds ----------

#[test]
fn esc_at_top_level_reports_back() {
    let mut p = d();
    assert_eq!(p.handle(Input::Esc, A), Some(None));
    assert_eq!(p.cancel(), Cancel::Back);
    assert_eq!(Picker::cancel(&p), Cancel::Back);
}

#[test]
fn q_and_ctrl_c_report_quit() {
    let mut p = d();
    assert_eq!(p.handle(Input::Char('q'), A), Some(None));
    assert_eq!(p.cancel(), Cancel::Quit);
    let mut p = d();
    assert_eq!(p.handle(Input::CtrlC, A), Some(None));
    assert_eq!(p.cancel(), Cancel::Quit);
}

#[test]
fn esc_in_search_and_help_only_closes_them() {
    let mut p = d();
    p.handle(Input::Char('/'), A);
    typ(&mut p, "wat");
    assert_eq!(p.handle(Input::Esc, A), None);
    assert_eq!(p.mode(), Mode::Dashboard);
    p.handle(Input::Char('?'), A);
    assert_eq!(p.handle(Input::Esc, A), None);
    assert_eq!(p.mode(), Mode::Dashboard);
    assert_eq!(p.handle(Input::Esc, A), Some(None));
    assert_eq!(p.cancel(), Cancel::Back);
}

#[test]
fn search_only_esc_is_back_and_ctrl_c_is_quit() {
    let mut p = d().search_only();
    typ(&mut p, "x");
    assert_eq!(p.handle(Input::Esc, A), Some(None));
    assert_eq!(p.cancel(), Cancel::Back);
    let mut p = d().search_only();
    assert_eq!(p.handle(Input::CtrlC, A), Some(None));
    assert_eq!(p.cancel(), Cancel::Quit);
    let mut p = d().search_only();
    assert_eq!(p.handle(Input::Char('q'), A), None, "q types in search");
    assert_eq!(p.query(), "q");
}

#[test]
fn wrappers_pass_the_cancel_kind_through() {
    let mut l = AutoComplete::new(vec![AcItem::from_opt("a   ~   b")], "T");
    assert_eq!(Picker::cancel(&l), Cancel::Quit, "default before any key");
    assert_eq!(l.handle(Input::Esc, A), Some(None));
    assert_eq!(Picker::cancel(&l), Cancel::Back);
    let mut m = Menu::new(default_items(), &MenuContext::default());
    assert_eq!(m.handle(Input::Esc, A), Some(None));
    assert_eq!(Picker::cancel(&m), Cancel::Back);
}

// ---------- texts ----------

#[test]
fn key_tables_say_back_only_when_opened_from_the_menu() {
    let top = bar_of(&dashboard_keys(5, false, false));
    assert!(!top.iter().any(|s| s.key == "Esc"));
    let back = bar_of(&dashboard_keys(5, false, true));
    let pos = |k: &str| back.iter().position(|s| s.key == k).unwrap();
    assert_eq!(back[pos("Esc")].label, "Back");
    assert_eq!(back[pos("q")].label, "Quit");
    assert_eq!(pos("Esc") + 1, pos("q"));
    let esc = |v: Vec<fsr::ui::dashboard::KeyHelp>| v.into_iter().find(|k| k.key == "Esc").unwrap();
    assert_eq!(esc(search_keys(true, false)).bar, "Cancel");
    assert_eq!(esc(search_keys(true, true)).bar, "Back");
    assert_eq!(
        esc(search_keys(false, true)).help,
        esc(search_keys(false, false)).help
    );
}

#[test]
fn dashboard_from_menu_shows_esc_back_in_bar_and_help() {
    let mut p = d().with_back(true);
    let t = render_text(&mut p, 140, 30);
    assert!(t.contains("[Esc] Back"), "{t}");
    assert!(t.contains("[q] Quit"));
    let help = format!("{:?}", p.help_lines());
    assert!(help.contains("Back to the menu"));
    assert!(help.contains("Quit fsr (Ctrl+C too)"));
    assert!(!help.contains("Quit (Esc and Ctrl+C too)"));
    let mut top = d();
    let t = render_text(&mut top, 140, 30);
    assert!(!t.contains("[Esc] Back"));
    assert!(format!("{:?}", top.help_lines()).contains("Quit (Esc and Ctrl+C too)"));
}

#[test]
fn search_list_from_menu_says_back_instead_of_cancel() {
    let list = || {
        AutoComplete::new(vec![AcItem::from_opt("a   ~   b")], "Choose task to run")
            .with_theme(TC)
            .with_clock(clock)
    };
    let t = render_text(&mut list().with_back(true), 100, 30);
    assert!(t.contains("[Esc] Back"), "{t}");
    assert!(!t.contains("[Esc] Cancel"));
    assert!(t.contains("Esc goes back"));
    let t = render_text(&mut list(), 100, 30);
    assert!(t.contains("[Esc] Cancel"));
    assert!(t.contains("Esc cancels"));
}

// ---------- menu preselection ----------

#[test]
fn menu_reopens_with_the_last_command_selected() {
    let m = Menu::new(default_items(), &MenuContext::default()).with_selected(Some("toc-file"));
    let d = m.dashboard();
    assert_eq!(d.groups()[d.group()].title, "Project");
    assert_eq!(d.selected().unwrap().name, "toc-file");
    assert_eq!(d.focus(), Focus::Right);
    let m = Menu::new(default_items(), &MenuContext::default()).with_selected(Some("greet"));
    assert_eq!(m.dashboard().selected().unwrap().name, "greet");
}

#[test]
fn unknown_or_no_name_keeps_the_default_selection() {
    let def = Menu::new(default_items(), &MenuContext::default());
    let want = def.dashboard().selected().unwrap().name.clone();
    for n in [None, Some("nope")] {
        let m = Menu::new(default_items(), &MenuContext::default()).with_selected(n);
        assert_eq!(m.dashboard().selected().unwrap().name, want);
        assert_eq!(m.dashboard().group(), def.dashboard().group());
    }
    let mut p = d();
    assert!(!p.select_name("missing"));
    assert!(p.select_name("job-25"));
    assert_eq!(sel(&p), "job-25");
    assert_eq!(p.handle(Input::Enter, A), Some(Some("job-25".into())));
}
