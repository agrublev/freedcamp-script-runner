//! The search list (`fsr list`, `fsr scripts`, file pickers; SPEC §1, §3):
//! the dashboard's search mode over one group. Snapshots, geometry, fuzz,
//! behaviour and clicks. Never touches the real clipboard.
mod common;

use common::*;
use fsr::ui::autocomplete::{AcItem, AutoComplete};
use fsr::ui::menu::MenuContext;
use fsr::ui::theme::{ColorLevel, Theme};
use fsr::ui::{Input, Picker};
use ratatui::layout::Rect;
use std::cell::RefCell;
use std::rc::Rc;

const TC: Theme = Theme::new(ColorLevel::TrueColor);
const NONE: Theme = Theme::new(ColorLevel::None);
const A: Rect = Rect::new(0, 0, 100, 30);

fn clock() -> String {
    "12:18:19".into()
}

fn project() -> MenuContext {
    MenuContext {
        project: "demo".into(),
        path: "~/demo".into(),
        version: "7.7.12".into(),
        fscripts: None,
    }
}

fn items(n: usize) -> Vec<AcItem> {
    (0..n)
        .map(|i| AcItem::from_opt(&format!("task{i}   ~   desc {i}")))
        .collect()
}

fn list(n: usize) -> AutoComplete {
    AutoComplete::new(items(n), "Choose task to run")
        .with_command("COMMAND", "fsr run ")
        .with_columns("TASK", "DESCRIPTION")
        .with_noun("tasks")
        .with_project(project())
        .with_theme(TC)
        .with_clock(clock)
}

fn files() -> AutoComplete {
    let items = [
        "README.md",
        "docs/guide.md",
        "src/lib/very/long/path/name.rs",
    ]
    .iter()
    .map(|p| AcItem::from_opt(p))
    .collect();
    AutoComplete::new(items, "Choose a file")
        .with_command("FILE", "")
        .with_icon("📄")
        .with_columns("FILE", "")
        .with_noun("files")
        .with_project(project())
        .with_theme(TC)
        .with_clock(clock)
}

fn typ(p: &mut AutoComplete, s: &str) {
    for c in s.chars() {
        p.handle(Input::Char(c), A);
    }
}

#[test]
fn starts_in_search_and_filters_from_the_first_key() {
    let mut p = list(40);
    let t = render_text(&mut p, 100, 30);
    assert!(t.contains("◉ CHOOSE TASK TO RUN · v7.7.12"), "{t}");
    assert!(t.contains("/ █"), "search row is already open");
    assert!(t.contains("40/40") && t.contains("TASK") && t.contains("DESCRIPTION"));
    assert!(t.contains("$ fsr run task0"), "command footer");
    typ(&mut p, "3");
    let names = p.dashboard().match_names();
    assert_eq!(
        &names[..4],
        ["task3", "task13", "task23", "task30"],
        "substring hits in original order first"
    );
    assert!(render_text(&mut p, 100, 30).contains("13/40"));
}

#[test]
fn enter_returns_the_item_and_esc_cancels() {
    let mut p = list(5);
    typ(&mut p, "task2");
    let got = p.handle(Input::Enter, A).unwrap().unwrap();
    assert_eq!(got.value, "task2");
    assert_eq!(got.sublabel, "desc 2");
    let mut p = list(5);
    assert_eq!(p.handle(Input::Esc, A), Some(None));
    assert_eq!(list(5).handle(Input::CtrlC, A), Some(None));
    let mut p = list(5);
    typ(&mut p, "zzz");
    assert_eq!(
        p.handle(Input::Enter, A),
        None,
        "no match: Enter does nothing"
    );
    assert!(render_text(&mut p, 100, 30).contains("No matches"));
}

#[test]
fn tab_completes_and_ctrl_u_clears() {
    let mut p = list(12);
    typ(&mut p, "task1");
    assert!(render_text(&mut p, 100, 30).contains("/ task1█"));
    p.handle(Input::Tab, A);
    assert_eq!(p.dashboard().query(), "task1");
    p.handle(Input::CtrlU, A);
    assert_eq!(p.dashboard().query(), "");
}

#[test]
fn arrows_page_and_wrap_move_the_selection() {
    let mut p = list(40);
    p.handle(Input::Down, A);
    assert_eq!(p.dashboard().selected().unwrap().name, "task1");
    p.handle(Input::End, A);
    assert_eq!(p.dashboard().selected().unwrap().name, "task39");
    p.handle(Input::Home, A);
    assert_eq!(p.dashboard().selected().unwrap().name, "task0");
    p.handle(Input::Up, A);
    assert_eq!(p.dashboard().selected().unwrap().name, "task39", "wraps");
    assert!(render_text(&mut p, 100, 30).contains("↑"), "scroll marker");
}

#[test]
fn click_on_a_result_row_returns_that_item() {
    let mut p = list(40);
    typ(&mut p, "3");
    let b = render(&mut p, 100, 30);
    let (x, y) = find(&b, "task13").unwrap();
    let got = p.handle(Input::Click { col: x, row: y }, A);
    assert_eq!(got.unwrap().unwrap().value, "task13");
}

#[test]
fn y_types_into_the_query_and_the_footer_has_no_copy_hint() {
    let copied = Rc::new(RefCell::new(0));
    let n = copied.clone();
    let mut p = list(3).with_copier(Box::new(move |_| {
        *n.borrow_mut() += 1;
        true
    }));
    typ(&mut p, "y");
    assert_eq!(p.dashboard().query(), "y");
    assert_eq!(*copied.borrow(), 0, "typing never copies");
    let t = render_text(&mut p, 100, 30);
    assert!(t.contains("⌘ COMMAND") && !t.contains("[y] Copy"), "{t}");
}

#[test]
fn file_list_hides_group_and_summary_columns() {
    let mut p = files();
    let t = render_text(&mut p, 100, 30);
    assert!(t.contains("FILE"), "{t}");
    assert!(!t.contains("GROUP") && !t.contains("DESCRIPTION"));
    assert!(
        t.contains("src/lib/very/long/path/name.rs"),
        "full path shown"
    );
    assert!(t.contains("⌘ FILE") && t.contains("$ README.md"), "{t}");
}

#[test]
fn colours_follow_the_theme_and_none_has_no_colour() {
    let b = render(&mut list(8), 100, 30);
    let (x, y) = find(&b, "task0").unwrap();
    assert!(style_at(&b, x, y).bg.is_some(), "selected row has the band");
    let mut p = list(8).with_theme(NONE);
    assert_no_color(&render(&mut p, 100, 30));
}

#[test]
fn snapshots_100x30_and_80x24() {
    let mut p = list(40);
    assert_snapshot("list_100x30", &render_text(&mut p, 100, 30));
    assert_snapshot("list_80x24", &render_text(&mut p, 80, 24));
    typ(&mut p, "ta");
    assert_snapshot("list_filtered_100x30", &render_text(&mut p, 100, 30));
    let mut f = files();
    assert_snapshot("list_files_100x30", &render_text(&mut f, 100, 30));
    assert_snapshot("list_files_80x24", &render_text(&mut f, 80, 24));
}

#[test]
fn frame_geometry_at_many_sizes() {
    for (w, h) in [(30, 8), (50, 12), (80, 24), (100, 30), (160, 50)] {
        for mut p in [list(40), files()] {
            typ(&mut p, "a");
            assert_frame_geometry(&render(&mut p, w, h));
        }
    }
}

#[test]
fn no_panic_fuzz_at_every_size() {
    let inputs = [
        Input::Char('t'),
        Input::Down,
        Input::PageDown,
        Input::End,
        Input::Tab,
        Input::Char('?'),
        Input::Backspace,
        Input::CtrlU,
        Input::Click { col: 5, row: 9 },
        Input::Home,
    ];
    for n in [0, 1, 40] {
        for w in [1, 2, 10, 29, 30, 50, 82, 120, 200] {
            for h in [1, 2, 7, 8, 12, 24, 60] {
                let area = Rect::new(0, 0, w, h);
                let mut p = list(n);
                for k in &inputs {
                    if p.handle(k.clone(), area).is_some() {
                        break;
                    }
                    render(&mut p, w, h);
                }
            }
        }
    }
}

#[test]
fn backspace_on_an_empty_query_does_nothing() {
    let mut p = list(5);
    assert_eq!(p.handle(Input::Backspace, A), None);
    assert_eq!(p.handle(Input::Backspace, A), None);
    typ(&mut p, "t");
    p.handle(Input::Backspace, A);
    assert_eq!(p.handle(Input::Backspace, A), None);
    assert!(render_text(&mut p, 100, 30).contains("5/5"));
    assert_eq!(p.handle(Input::Esc, A), Some(None), "Esc still cancels");
}

#[test]
fn welcome_line_does_not_mention_help() {
    let t = render_text(&mut list(3), 100, 30);
    assert!(
        t.contains("Type to filter · Tab completes · Enter chooses · Esc cancels"),
        "{t}"
    );
    assert!(!t.contains("[?]"));
}

#[test]
fn ghost_completion_is_dim_so_it_differs_without_colour() {
    use ratatui::style::Modifier;
    let mut p = list(3).with_theme(NONE);
    typ(&mut p, "tas");
    let b = render(&mut p, 100, 30);
    let (x, y) = find(&b, "/ tas█").unwrap();
    let typed = style_at(&b, x + 2, y);
    let ghost = style_at(&b, x + 6, y);
    assert!(!typed.add_modifier.contains(Modifier::DIM));
    assert!(ghost.add_modifier.contains(Modifier::DIM));
    assert_eq!(text_at(&b, x + 6, y), "k");
}

fn text_at(b: &ratatui::buffer::Buffer, x: u16, y: u16) -> String {
    b[(x, y)].symbol().to_string()
}

#[test]
fn long_file_names_end_in_an_ellipsis_at_60x20() {
    let long = format!("{}file.rs", "dir/".repeat(30));
    let items = vec![AcItem::from_opt(&long), AcItem::from_opt("short.md")];
    let mut p = AutoComplete::new(items, "Choose a file")
        .with_command("FILE", "")
        .with_icon("📄")
        .with_columns("FILE", "")
        .with_noun("files")
        .with_project(project())
        .with_theme(TC)
        .with_clock(clock);
    let rows = lines(&render(&mut p, 60, 20));
    let row = rows.iter().find(|r| r.contains("▸ 📄 dir/")).unwrap();
    assert!(row.trim_end().ends_with("… │"), "{row}");
    assert_frame_geometry(&render(&mut p, 60, 20));
}

#[test]
fn results_show_the_list_icon_even_without_colour() {
    for (icon, theme) in [("📋", TC), ("📜", NONE)] {
        let mut p = list(3).with_icon(icon).with_theme(theme);
        let t = render_text(&mut p, 100, 30);
        assert!(t.contains(&format!("▸ {icon} task0")), "{t}");
        assert!(t.contains(&format!("  {icon} task1")), "{t}");
        assert_frame_geometry(&render(&mut p, 100, 30));
    }
    let t = render_text(&mut files(), 100, 30);
    assert!(t.contains("▸ 📄 README.md"), "{t}");
}
