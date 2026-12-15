//! The shared chrome (`fsr::ui::chrome`) drawn as one alexa-style demo screen
//! through the test helpers in `tests/common`: frame geometry at many sizes,
//! no panics at any size, shortcut-bar dropping, colour levels and snapshots.
mod common;

use common::{
    assert_frame_geometry, assert_geometry_or_too_small, assert_no_color, assert_snapshot, draw,
    find, lines, render, render_text, style_at, sweep_sizes,
};
use fsr::ui::chrome::{self, Header, Layout, LayoutSpec, Severity, Shortcut, Status, StatusMsg};
use fsr::ui::theme::{ColorLevel, Role, Theme};
use fsr::ui::{Input, Picker};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};

const TC: Theme = Theme::new(ColorLevel::TrueColor);
const NONE: Theme = Theme::new(ColorLevel::None);

/// A static screen built only from chrome helpers (what the dashboard will be).
struct Demo {
    theme: Theme,
    focus_left: bool,
    groups: Vec<(&'static str, String)>,
    items: Vec<(String, String, Option<char>)>,
    group: usize,
    item: usize,
}

fn demo(theme: Theme) -> Demo {
    let groups = [
        ("★", "Recent"),
        ("🎉", "Fun"),
        ("🔨", "Build"),
        ("💻", "Development"),
        ("📦", "Release"),
        ("🧪", "Testing"),
        ("🌐", "Website"),
    ];
    let mut items: Vec<(String, String, Option<char>)> = vec![
        (
            "build".into(),
            "Compiles the release binary to target/release/fsr".into(),
            Some('b'),
        ),
        (
            "watch".into(),
            "Starts cargo watch so every change is recompiled".into(),
            None,
        ),
        (
            "ünïcödé-日本語".into(),
            "wide 日本語 text and emoji 🚀 in a summary".into(),
            None,
        ),
    ];
    for i in 0..20 {
        items.push((format!("task-{i}"), format!("summary number {i}"), None));
    }
    Demo {
        theme,
        focus_left: false,
        groups: groups.iter().map(|(i, t)| (*i, t.to_string())).collect(),
        items,
        group: 2,
        item: 0,
    }
}

fn header() -> Header {
    Header {
        title: "fsr script runner".into(),
        version: "7.7.12".into(),
        status: Status {
            ok: true,
            text: "fscripts.md · 13 tasks · 6 groups".into(),
        },
        project: "freedcamp-script-runner".into(),
        path: "~/DEVELOPMENT/freedcamp-script-runner".into(),
        third: Line::from(vec![
            Span::styled("Last run: ", TC.fg(Role::Muted)),
            Span::styled("★ build", TC.fg(Role::Warn)),
            Span::styled(" · Today at 10:49 PM", TC.fg(Role::Muted)),
        ]),
    }
}

fn bar() -> Vec<Shortcut> {
    [
        ("Enter", "Run"),
        ("/", "Search"),
        ("1-7", "Group"),
        ("←→", "Pane"),
        ("y", "Copy cmd"),
        ("?", "Help"),
        ("q", "Quit"),
        ("PgUp/PgDn", "Page"),
        ("Home/End", "First/Last"),
    ]
    .iter()
    .map(|(k, l)| Shortcut::new(*k, *l))
    .collect()
}

impl Demo {
    /// Title row, rule, then a scrolled list; returns the selected row's y.
    fn pane(
        &self,
        buf: &mut Buffer,
        r: Rect,
        title: &str,
        rows: &[String],
        sel: usize,
        focused: bool,
    ) {
        let t = self.theme;
        if r.height == 0 {
            return;
        }
        chrome::draw_pane_title(buf, Rect { height: 1, ..r }, title, focused, t);
        if r.height < 2 {
            return;
        }
        chrome::draw_pane_rule(buf, Rect::new(r.x, r.y + 1, r.width, 1), t);
        let list_h = r.height.saturating_sub(2) as usize;
        let v = chrome::scroll_view(sel, rows.len(), list_h, 0);
        let mut y = r.y + 2;
        let row = |y: u16| Rect::new(r.x, y, r.width, 1);
        if v.up() {
            chrome::draw_scroll_marker(buf, row(y), true, v.above, t);
            y += 1;
        }
        for (i, text) in rows.iter().enumerate().skip(v.offset).take(v.rows) {
            let c = chrome::pad(row(y));
            let (ptr, st) = match (i == sel, focused) {
                (true, true) => {
                    chrome::draw_band(buf, row(y), t);
                    ("▸ ", t.bold(Role::Text))
                }
                (true, false) => ("▹ ", t.fg(Role::AccentSoft)),
                _ => ("  ", t.fg(Role::Body)),
            };
            let x = chrome::put(buf, c.x, y, ptr, c.width as usize, t.fg(Role::Accent));
            let left = c.right().saturating_sub(x) as usize;
            chrome::put(buf, x, y, &chrome::ellipsize(text, left), left, st);
            y += 1;
        }
        if v.down() {
            chrome::draw_scroll_marker(buf, row(y), false, v.below, t);
        }
    }
}

impl Picker for Demo {
    type Out = ();
    fn handle(&mut self, _: Input, _: Rect) -> Option<Option<()>> {
        None
    }
    fn render(&mut self, area: Rect, buf: &mut Buffer) {
        let t = self.theme;
        if chrome::too_small(area) {
            chrome::draw_too_small(buf, area, t);
            return;
        }
        let lay = Layout::compute(area, &LayoutSpec::default());
        chrome::draw_skeleton(buf, &lay, true, t);
        chrome::draw_header(buf, lay.header, &header(), t);
        let p = chrome::split_panes(lay.body, area.width);
        let groups: Vec<String> = self
            .groups
            .iter()
            .enumerate()
            .map(|(i, (icon, title))| format!("{} {icon} {title}", i + 1))
            .collect();
        let items: Vec<String> = self
            .items
            .iter()
            .map(|(n, s, _)| format!("{n:<10} {s}"))
            .collect();
        self.pane(
            buf,
            p.left,
            "GROUPS [1-7]",
            &groups,
            self.group,
            self.focus_left,
        );
        self.pane(
            buf,
            p.right,
            "TASKS [→ / Enter]",
            &items,
            self.item,
            !self.focus_left,
        );
        chrome::draw_shortcut_bar(buf, lay.shortcuts, &bar(), t);
        if let Some(s) = lay.status {
            let msg = StatusMsg {
                time: "12:18:19".into(),
                text: "Welcome! Press [/] to search, [?] for shortcuts.".into(),
                severity: Severity::Info,
            };
            chrome::draw_status_line(buf, s, &msg, t);
        }
        if let Some(f) = lay.footer {
            chrome::draw_command_footer(buf, f, "COMMAND", "fsr run build", t);
        }
    }
}

#[test]
fn snapshots_100x30_and_80x24() {
    let mut d = demo(TC);
    assert_snapshot("chrome_demo_100x30", &render_text(&mut d, 100, 30));
    assert_snapshot("chrome_demo_80x24", &render_text(&mut d, 80, 24));
    d.focus_left = true;
    assert_snapshot(
        "chrome_demo_left_focus_100x30",
        &render_text(&mut d, 100, 30),
    );
}

#[test]
fn frame_geometry_holds_at_every_size() {
    for theme in [TC, NONE, Theme::new(ColorLevel::Ansi16)] {
        for focus_left in [false, true] {
            let mut d = demo(theme);
            d.focus_left = focus_left;
            d.item = 12;
            for (w, h) in sweep_sizes() {
                assert_geometry_or_too_small(&render(&mut d, w, h));
            }
        }
    }
}

#[test]
fn never_panics_at_any_size_or_content() {
    let mut cases = vec![demo(TC)];
    let mut empty = demo(NONE);
    empty.groups.clear();
    empty.items.clear();
    cases.push(empty);
    let mut long = demo(TC);
    long.items
        .push(("x".repeat(500), "🔨".repeat(300), Some('x')));
    long.groups.push(("📁", "日本語".repeat(80)));
    long.item = long.items.len() - 1;
    long.group = long.groups.len() - 1;
    cases.push(long);
    for d in &mut cases {
        for w in (1..=40).chain([60, 81, 82, 120, 200]) {
            for h in (1..=14).chain([24, 30, 60]) {
                render(d, w, h);
            }
        }
    }
}

#[test]
fn too_small_screen_below_30x8() {
    let mut d = demo(TC);
    for (w, h) in [(29, 20), (60, 7), (10, 3)] {
        let t = render_text(&mut d, w, h);
        assert!(t.contains("terminal too small") || w < 18, "{w}x{h}:\n{t}");
        assert!(!t.contains('╭'), "{w}x{h}:\n{t}");
    }
    assert!(render_text(&mut d, 30, 8).starts_with('╭'));
}

#[test]
fn selected_row_is_band_in_truecolor_and_reversed_without_colour() {
    let b = render(&mut demo(TC), 100, 30);
    let (x, y) = find(&b, "▸ build").unwrap();
    assert_eq!(style_at(&b, x, y).bg, TC.color(Role::Band));
    assert_eq!(
        style_at(&b, x + 20, y).bg,
        TC.color(Role::Band),
        "band spans the row"
    );
    assert!(style_at(&b, x + 2, y).add_modifier.contains(Modifier::BOLD));
    let (_, y2) = find(&b, "watch").unwrap();
    assert_ne!(style_at(&b, x + 20, y2).bg, TC.color(Role::Band));

    let b = render(&mut demo(NONE), 100, 30);
    let (x, y) = find(&b, "▸ build").unwrap();
    let st = style_at(&b, x + 20, y);
    assert!(
        st.add_modifier
            .contains(Modifier::REVERSED | Modifier::BOLD)
    );
    let b16 = render(&mut demo(Theme::new(ColorLevel::Ansi16)), 100, 30);
    let (x, y) = find(&b16, "▸ build").unwrap();
    assert!(
        style_at(&b16, x, y)
            .add_modifier
            .contains(Modifier::REVERSED)
    );
}

#[test]
fn no_colour_anywhere_at_level_none() {
    for (w, h) in [(100, 30), (80, 24), (30, 8), (10, 4)] {
        assert_no_color(&render(&mut demo(NONE), w, h));
    }
    // the header's third row was styled with a truecolor theme: still stripped
    let b = render(&mut demo(NONE), 100, 30);
    assert!(find(&b, "Last run: ★ build").is_some());
}

#[test]
fn focused_pane_title_is_accent_or_prefixed() {
    let b = render(&mut demo(TC), 100, 30);
    let (x, y) = find(&b, "TASKS").unwrap();
    let st = style_at(&b, x, y);
    assert_eq!(st.fg, TC.color(Role::Accent));
    assert!(st.add_modifier.contains(Modifier::BOLD));
    let (x, y) = find(&b, "GROUPS").unwrap();
    assert_eq!(style_at(&b, x, y).fg, TC.color(Role::Body));
    let b = render(&mut demo(NONE), 100, 30);
    assert!(find(&b, "▸ TASKS").is_some());
    assert!(find(&b, "▸ GROUPS").is_none());
}

#[test]
fn header_status_dot_and_row_dropping() {
    let b = render(&mut demo(TC), 100, 30);
    let (x, y) = find(&b, "● fscripts.md").unwrap();
    assert_eq!((y, x + 35 + 1), (1, 99), "right-aligned, one padding cell");
    assert_eq!(style_at(&b, x, y).fg, TC.color(Role::Ok));
    let mut h = header();
    h.status = Status {
        ok: false,
        text: "no fscripts.md".into(),
    };
    let b = draw(100, 3, |a, buf| chrome::draw_header(buf, a, &h, TC));
    let (x, y) = find(&b, "● no fscripts.md").unwrap();
    assert_eq!(style_at(&b, x, y).fg, TC.color(Role::Err));
    // 23 rows: header row 3 dropped, row 2 kept
    let t = render_text(&mut demo(TC), 100, 23);
    assert!(t.contains("Project: ◉ freedcamp-script-runner"));
    assert!(!t.contains("Last run"));
    let t = render_text(&mut demo(TC), 100, 20);
    assert!(!t.contains("Project:") && !t.contains("Welcome!"), "{t}");
    // the title row survives at the minimum size, clipped with …
    let t = render_text(&mut demo(TC), 30, 9);
    assert!(
        t.lines().nth(1).unwrap().contains("◉ FSR SCRIPT RUNNER"),
        "{t}"
    );
}

#[test]
fn shortcut_bar_drops_whole_pairs() {
    let all = bar();
    for w in [20u16, 33, 47, 60, 82, 100, 140] {
        let b = draw(w, 2, |a, buf| {
            chrome::draw_shortcut_bar(buf, a, &all, TC);
        });
        let shown = lines(&b).join(" ");
        for s in &all {
            let pair = format!("[{}] {}", s.key, s.label);
            let key = format!("[{}]", s.key);
            assert_eq!(
                shown.contains(&pair),
                shown.contains(&key),
                "w={w}: half a pair of {pair:?} in {shown:?}"
            );
        }
        assert!(!shown.contains('…'), "never clipped: {shown}");
    }
    let one = draw(40, 1, |a, buf| {
        assert_eq!(chrome::draw_shortcut_bar(buf, a, &all, TC), 3);
    });
    assert_eq!(
        lines(&one)[0].trim_end(),
        " [Enter] Run  [/] Search  [1-7] Group"
    );
    let (x, _) = find(&one, "[/]").unwrap();
    assert_eq!(style_at(&one, x, 0).fg, TC.color(Role::Accent));
    assert_eq!(style_at(&one, x + 4, 0).fg, TC.color(Role::Body));
}

#[test]
fn status_line_and_footer() {
    let msg = StatusMsg {
        time: "09:00:00".into(),
        text: "✓ Copied: fsr run build".into(),
        severity: Severity::Ok,
    };
    let b = draw(60, 3, |a, buf| {
        chrome::draw_status_line(buf, Rect { height: 1, ..a }, &msg, TC);
        chrome::draw_command_footer(buf, Rect::new(0, 1, 60, 2), "COMMAND", "fsr run build", TC);
    });
    let l = lines(&b);
    assert_eq!(l[0].trim_end(), " • 09:00:00  ✓ Copied: fsr run build");
    assert_eq!(l[1].trim_end(), " ⌘ COMMAND  [y] Copy");
    assert_eq!(l[2].trim_end(), " $ fsr run build");
    let (x, y) = find(&b, "✓").unwrap();
    assert_eq!(style_at(&b, x, y).fg, TC.color(Role::Ok));
    let (x, y) = find(&b, "fsr run build").unwrap();
    assert_eq!((y, style_at(&b, x, y).fg), (0, TC.color(Role::Ok)));
    let (x, y) = find(&b, "$").unwrap();
    assert_eq!(style_at(&b, x, y).fg, TC.color(Role::Accent));
    assert_eq!(style_at(&b, x + 2, y).fg, TC.color(Role::Text));
    // long text is ellipsized inside the row
    let long = StatusMsg {
        text: "x".repeat(100),
        ..msg
    };
    let b = draw(30, 1, |a, buf| chrome::draw_status_line(buf, a, &long, TC));
    assert!(lines(&b)[0].ends_with("x… "), "{:?}", lines(&b));
}

#[test]
fn scroll_markers_show_hidden_counts() {
    let mut d = demo(TC);
    let t = render_text(&mut d, 100, 24);
    assert!(t.contains("↓ "), "{t}");
    d.item = d.items.len() - 1;
    let t = render_text(&mut d, 100, 24);
    assert!(t.contains("↑ ") && !t.contains("↓ "), "{t}");
}

#[test]
fn split_joints_line_up_with_the_divider() {
    let b = render(&mut demo(TC), 100, 30);
    let lay = Layout::compute(Rect::new(0, 0, 100, 30), &LayoutSpec::default());
    let p = chrome::split_panes(lay.body, 100);
    assert_eq!(b[(p.divider_x, lay.above_body())].symbol(), "┬");
    assert_eq!(b[(p.divider_x, lay.below_body())].symbol(), "┴");
    for y in lay.body.y..lay.body.bottom() {
        assert_eq!(b[(p.divider_x, y)].symbol(), "│", "row {y}");
    }
    for &y in &lay.rules[1..] {
        assert_eq!(b[(p.divider_x + 3, y)].symbol(), "─");
    }
}

#[test]
#[should_panic(expected = "ends with")]
fn geometry_check_catches_a_wide_symbol_over_the_border() {
    let b = draw(40, 10, |a, buf| {
        chrome::draw_frame(buf, a, TC);
        // bypasses `put`'s clipping: a 2-wide emoji whose 2nd half is the border
        buf.set_string(38, 3, "🔨", Style::new());
    });
    assert_frame_geometry(&b);
}

#[test]
#[should_panic(expected = "covers")]
fn geometry_check_catches_text_hidden_under_a_wide_symbol() {
    let b = draw(40, 10, |a, buf| {
        chrome::draw_frame(buf, a, TC);
        buf.set_string(5, 3, "🔨", Style::new());
        buf.set_string(6, 3, "x", Style::new());
    });
    assert_frame_geometry(&b);
}
