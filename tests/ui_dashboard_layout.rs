//! The reusable `Dashboard` (SPEC §2, §8): clicks at coordinates found in
//! the rendered screen, compact / short / tiny layouts, scroll markers,
//! colour levels, the frame-geometry invariant, no-panic fuzz and snapshots.
mod common;

use common::dashboard::*;
use common::*;
use fsr::ui::dashboard::{Context, Dashboard, Entry, Focus, Group, Labels};
use fsr::ui::theme::{ColorLevel, Role, Theme};
use fsr::ui::{Input, Picker};
use ratatui::layout::Rect;
use ratatui::style::Modifier;

// ---------- mouse ----------

#[test]
fn click_a_group_selects_it_and_an_entry_runs_it() {
    let mut p = d();
    let b = render(&mut p, 100, 30);
    let (x, y) = find(&b, "Testing").unwrap();
    assert_eq!(p.handle(Input::Click { col: x, row: y }, A), None);
    assert_eq!((p.group(), p.focus()), (2, Focus::Left));
    let b = render(&mut p, 100, 30);
    let (x, y) = find(&b, "Runs the suite").unwrap();
    assert_eq!(
        p.handle(Input::Click { col: x, row: y }, A),
        Some(Some("test".into()))
    );
}

#[test]
fn click_outside_lists_and_on_markers_does_nothing() {
    let mut p = d();
    p.handle(Input::Char('4'), A);
    let b = render(&mut p, 100, 30);
    let (x, y) = find(&b, "more").unwrap();
    assert_eq!(p.handle(Input::Click { col: x, row: y }, A), None);
    let (x, y) = find(&b, "COMMAND").unwrap();
    assert_eq!(p.handle(Input::Click { col: x, row: y }, A), None);
    assert_eq!(p.handle(Input::Click { col: 0, row: 0 }, A), None);
    assert_eq!(sel(&p), "job-00");
}

#[test]
fn click_a_scrolled_entry() {
    let mut p = d();
    p.handle(Input::Char('4'), A);
    p.handle(Input::End, A);
    let b = render(&mut p, 100, 30);
    let (x, y) = find(&b, "job number 27").unwrap();
    assert_eq!(
        p.handle(Input::Click { col: x, row: y }, A),
        Some(Some("job-27".into()))
    );
}

#[test]
fn click_a_search_result() {
    let mut p = d();
    typ(&mut p, "/");
    let b = render(&mut p, 100, 30);
    let (x, y) = find(&b, "Rebuilds on change").unwrap();
    assert_eq!(
        p.handle(Input::Click { col: x, row: y }, A),
        Some(Some("watch".into()))
    );
}

#[test]
fn compact_group_row_arrows_are_clickable() {
    let a = Rect::new(0, 0, 80, 24);
    let mut p = d();
    let b = render(&mut p, 80, 24);
    let (x, y) = find(&b, "Recent ▸").unwrap();
    let next_x = x + "Recent ".len() as u16;
    p.handle(
        Input::Click {
            col: next_x,
            row: y,
        },
        a,
    );
    assert_eq!(p.group(), 1);
    let b = render(&mut p, 80, 24);
    let (x, y) = find(&b, "◂").unwrap();
    p.handle(Input::Click { col: x, row: y }, a);
    assert_eq!(p.group(), 0);
}

// ---------- compact, short and tiny terminals ----------

#[test]
fn compact_layout_below_82_columns() {
    let a = Rect::new(0, 0, 81, 24);
    let mut p = d();
    let t = render_text(&mut p, 81, 24);
    assert!(t.contains("Group: ◂ 1/5 ★  Recent ▸"), "{t}");
    assert!(!t.contains("GROUPS"));
    p.handle(Input::Right, a);
    assert_eq!(p.group(), 1, "→ changes the group");
    p.handle(Input::Tab, a);
    assert_eq!(p.group(), 2);
    p.handle(Input::Left, a);
    assert_eq!(p.group(), 1);
    p.handle(Input::Char('3'), a);
    assert_eq!(p.group(), 2);
    assert_eq!(p.focus(), Focus::Right);
    assert!(render_text(&mut d(), 82, 24).contains("GROUPS [1-5]"));
}

#[test]
fn short_terminals_drop_parts_in_spec_order() {
    let mut p = d();
    let has = |h: u16, s: &str| render_text(&mut d(), 100, h).contains(s);
    assert!(has(24, "Last run:") && has(24, "12:18:19"));
    assert!(!has(23, "Last run:") && has(23, "Project:"));
    assert!(!has(22, "Project:") && has(22, "12:18:19"));
    assert!(!has(21, "12:18:19") && has(21, "[Home/End]"));
    assert!(has(15, "$ fsr run build") && has(15, "[Enter] Run"));
    assert!(!has(14, "[Home/End]"));
    for h in 8..=30 {
        let b = render(&mut p, 100, h);
        assert_frame_geometry(&b);
        assert!(text(&b).contains("build"), "a list row stays at h={h}");
    }
}

#[test]
fn terminal_too_small_below_30x8() {
    for (w, h) in [(29, 30), (100, 7), (10, 3)] {
        let t = render_text(&mut d(), w, h);
        assert!(t.contains("terminal too small") || w < 18, "{w}x{h}");
    }
    let mut p = d();
    let tiny = Rect::new(0, 0, 10, 4);
    assert_eq!(p.handle(Input::Click { col: 1, row: 1 }, tiny), None);
    assert_eq!(p.handle(Input::Enter, tiny), Some(Some("build".into())));
}

#[test]
fn scroll_markers_show_hidden_counts() {
    let mut p = d();
    p.handle(Input::Char('4'), A);
    // shown rows + the marker count always add up to the 30 entries
    let hidden = |t: &str, m: &str| -> usize {
        let line = t.lines().find(|l| l.contains(m)).expect(m);
        let n = line.split(m).nth(1).unwrap().trim_start();
        n.split(' ').next().unwrap().parse().unwrap()
    };
    let t = render_text(&mut p, 100, 30);
    let shown = t
        .lines()
        .filter(|l| l.contains("job number") && !l.contains("longer"))
        .count();
    assert_eq!(shown + hidden(&t, "↓ "), 30, "{t}");
    p.handle(Input::End, A);
    let t = render_text(&mut p, 100, 30);
    let shown = t
        .lines()
        .filter(|l| l.contains("job number") && !l.contains("longer"))
        .count();
    assert_eq!(shown + hidden(&t, "↑ "), 30, "{t}");
    assert!(!t.contains("↓ "), "{t}");
}

#[test]
fn screen_id_changes_with_the_layout_mode() {
    let mut p = d();
    let mut ids = Vec::new();
    render(&mut p, 100, 30);
    ids.push(p.screen_id());
    p.handle(Input::Char('/'), A);
    ids.push(p.screen_id());
    p.handle(Input::Esc, A);
    p.handle(Input::Char('?'), A);
    ids.push(p.screen_id());
    p.handle(Input::Esc, A);
    render(&mut p, 80, 24);
    ids.push(p.screen_id());
    render(&mut p, 20, 5);
    ids.push(p.screen_id());
    let mut uniq = ids.clone();
    uniq.sort();
    uniq.dedup();
    assert_eq!(uniq.len(), ids.len(), "{ids:?}");
}

// ---------- styles ----------

#[test]
fn selected_row_band_and_pointer_styles() {
    let mut p = d();
    let b = render(&mut p, 100, 30);
    let (x, y) = find(&b, "▸ build").unwrap();
    assert_eq!(style_at(&b, x, y).fg, TC.color(Role::Accent));
    assert_eq!(style_at(&b, x + 2, y).bg, TC.color(Role::Band));
    assert!(style_at(&b, x + 2, y).add_modifier.contains(Modifier::BOLD));
    assert_eq!(
        style_at(&b, x + 40, y).bg,
        TC.color(Role::Band),
        "band spans the row"
    );
    let (x, y) = find(&b, "▹").unwrap();
    assert_eq!(style_at(&b, x, y).fg, TC.color(Role::AccentSoft));
    assert_ne!(style_at(&b, x, y).bg, TC.color(Role::Band));
    let (x, y) = find(&b, "TASKS").unwrap();
    assert_eq!(style_at(&b, x, y).fg, TC.color(Role::Accent));
    p.handle(Input::Char('2'), A);
    let b = render(&mut p, 100, 30);
    let (x, y) = find(&b, "[b]").unwrap();
    assert_eq!(style_at(&b, x, y).fg, TC.color(Role::Accent));
}

#[test]
fn no_colour_level_uses_reverse_and_no_colours() {
    let mut p = dash(NONE);
    for setup in [
        vec![],
        vec![Input::Char('/')],
        vec![Input::Esc, Input::Char('?')],
    ] {
        keys(&mut p, &setup);
        let b = render(&mut p, 100, 30);
        assert_no_color(&b);
    }
    let mut p = dash(NONE);
    let b = render(&mut p, 100, 30);
    let (x, y) = find(&b, "▸ build").unwrap();
    let m = style_at(&b, x + 2, y).add_modifier;
    assert!(m.contains(Modifier::REVERSED) && m.contains(Modifier::BOLD));
    assert!(text(&b).contains("▸ TASKS"), "focused title keeps a marker");
    let mut p = dash(Theme::new(ColorLevel::Ansi16));
    let b = render(&mut p, 100, 30);
    let (x, y) = find(&b, "▸ build").unwrap();
    assert!(
        style_at(&b, x + 2, y)
            .add_modifier
            .contains(Modifier::REVERSED)
    );
}

// ---------- geometry and fuzz ----------

fn screens(theme: Theme) -> Vec<Dashboard> {
    let mut v = vec![dash(theme)];
    let mut left = dash(theme);
    left.handle(Input::Left, A);
    v.push(left);
    for setup in [
        vec![Input::Char('4'), Input::End],
        vec![Input::Char('/'), Input::Char('j')],
        vec![Input::Char('/'), Input::Char('#')],
        vec![Input::Char('?'), Input::PageDown],
        vec![Input::Char('5')],
    ] {
        let mut p = dash(theme);
        keys(&mut p, &setup);
        v.push(p);
    }
    v
}

#[test]
fn frame_geometry_holds_on_every_screen_and_size() {
    for theme in [TC, NONE] {
        for mut p in screens(theme) {
            for (w, h) in sweep_sizes() {
                assert_geometry_or_too_small(&render(&mut p, w, h));
            }
        }
    }
}

fn odd_groups() -> Vec<Vec<Group>> {
    let long = "x".repeat(400);
    let wide = "日本語🚀".repeat(60);
    let weird = vec![
        Group::new(
            wide.clone(),
            long.clone(),
            vec![
                Entry::new(long.clone())
                    .summary(wide.clone())
                    .detail(wide.clone())
                    .code(long.clone(), format!("{wide}\n\n{long}"))
                    .meta(wide.clone())
                    .icon("🚀"),
                Entry::new("").hotkey('x'),
            ],
        ),
        Group::new("", "", vec![]),
    ];
    let many: Vec<Group> = (0..15)
        .map(|i| Group::new("🧩", format!("g{i}"), vec![Entry::new(format!("e{i}"))]))
        .collect();
    vec![vec![], vec![Group::new("📁", "empty", vec![])], weird, many]
}

#[test]
fn never_panics_at_any_size_with_odd_content() {
    let inputs = [
        Input::Down,
        Input::Left,
        Input::End,
        Input::Char('/'),
        Input::Char('日'),
        Input::Tab,
        Input::PageDown,
        Input::Esc,
        Input::Char('?'),
        Input::Down,
        Input::Char('z'),
        Input::Char('y'),
        Input::Click { col: 3, row: 7 },
    ];
    for gs in odd_groups() {
        let mut p = Dashboard::new(gs, Context::default(), Labels::default())
            .with_theme(TC)
            .with_clock(clock);
        for (n, i) in inputs.iter().enumerate() {
            let w = [1, 5, 30, 81, 100, 200][n % 6];
            let h = [1, 3, 8, 24, 60][n % 5];
            p.handle(i.clone(), Rect::new(0, 0, w, h));
            for (w, h) in [
                (1, 1),
                (2, 2),
                (29, 7),
                (30, 8),
                (45, 12),
                (81, 24),
                (120, 40),
            ] {
                let b = render(&mut p, w, h);
                if w >= 30 && h >= 8 {
                    assert_frame_geometry(&b);
                }
            }
        }
    }
}

#[test]
fn many_groups_show_a_dot_after_nine() {
    let gs = odd_groups().pop().unwrap();
    let mut p = Dashboard::new(gs, Context::default(), Labels::default()).with_theme(TC);
    p.handle(Input::Left, A);
    p.handle(Input::End, A);
    let t = render_text(&mut p, 100, 30);
    assert!(t.contains("▸ · 🧩 g14"), "{t}");
    assert!(t.contains("GROUPS [1-9]"));
}

#[test]
fn snapshots() {
    let mut p = d();
    assert_snapshot("dashboard_100x30", &render_text(&mut p, 100, 30));
    p.handle(Input::Char('4'), A);
    p.handle(Input::Left, A);
    assert_snapshot("dashboard_left_focus_100x30", &render_text(&mut p, 100, 30));
    assert_snapshot("dashboard_compact_80x24", &render_text(&mut d(), 80, 24));
    let mut s = d().search_only();
    typ(&mut s, "bu");
    assert_snapshot("search_list_100x30", &render_text(&mut s, 100, 30));
    assert_snapshot("search_list_80x24", &render_text(&mut s, 80, 24));
}

#[test]
fn labels_default_welcome_on_status_line() {
    let t = render_text(&mut d(), 100, 30);
    assert!(t.contains("• 12:18:19  Welcome! Press [/] to search, [?] for shortcuts."));
    assert!(t.contains("$ fsr run build"));
    assert!(t.contains("bash  echo build"));
}
