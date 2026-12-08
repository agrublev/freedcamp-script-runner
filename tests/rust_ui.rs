//! TestBackend snapshot tests for the ratatui pickers. `tests/ui_snapshots/node/*`
//! are text screens of the *Node/ink* pickers captured in a 100x30 pty
//! (see /workspace/ui-compare/capture.py); the Rust render must match them.
//! The one deliberate difference is the command menu footer, which adds the
//! type-to-filter hints (`type`, `⇥`) that the Node menu does not have.
use fsr::ui::autocomplete::{AcItem, AutoComplete};
use fsr::ui::menu::{Menu, default_items};
use fsr::ui::task_picker::{Kind, TaskPicker, build_main, filter_list, first_sel, next_sel};
use fsr::ui::{Input, Picker};
use ratatui::{Terminal, backend::TestBackend, layout::Rect};
use std::path::Path;

const W: u16 = 100;
const H: u16 = 30;

fn area() -> Rect {
    Rect::new(0, 0, W, H)
}

fn screen<P: Picker>(p: &mut P) -> String {
    let mut t = Terminal::new(TestBackend::new(W, H)).unwrap();
    t.draw(|f| {
        let a = f.area();
        p.render(a, f.buffer_mut())
    })
    .unwrap();
    let buf = t.backend().buffer().clone();
    (0..H)
        .map(|y| {
            (0..W)
                .map(|x| buf[(x, y)].symbol().to_string())
                .collect::<String>()
                .trim_end()
                .to_string()
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn node(name: &str) -> String {
    let p = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/ui_snapshots/node")
        .join(format!("{name}.txt"));
    let s = std::fs::read_to_string(p).unwrap();
    s.lines()
        .skip(1)
        .map(str::trim_end)
        .collect::<Vec<_>>()
        .join("\n")
}

fn assert_screen(got: &str, want: &str, name: &str) {
    if got != want {
        let diff: Vec<String> = got
            .lines()
            .zip(want.lines())
            .enumerate()
            .filter(|(_, (a, b))| a != b)
            .map(|(i, (a, b))| format!("row {i}\n rust: {a}\n node: {b}"))
            .take(5)
            .collect();
        panic!("{name} differs from Node:\n{}", diff.join("\n"));
    }
}

fn parsed() -> fsr::parse::Parsed {
    let md = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/ui_snapshots/fscripts.md"),
    )
    .unwrap();
    fsr::parse::parse(fsr::parse::strip_toc(&md))
}

fn recents() -> Vec<String> {
    // the times captured in tests/ui_snapshots/node/start.00.txt
    let s = node("start.00");
    let times: Vec<String> = s
        .lines()
        .filter_map(|l| {
            l.split(" ~ ")
                .nth(1)
                .filter(|t| t.contains("Today at"))
                .map(|t| t.trim_end_matches(['│', ' ']).to_string())
        })
        .collect();
    vec![
        format!("build   ~   {}", times[0]),
        format!("test   ~   {}", times[1]),
    ]
}

#[test]
fn task_picker_matches_node_screens() {
    let mut p = TaskPicker::new(parsed(), recents(), W);
    let steps: &[(Option<Input>, &str)] = &[
        (None, "start.00"),
        (Some(Input::Down), "start.01"),
        (Some(Input::Down), "start.02"),
        (Some(Input::Down), "start.03"),
        (Some(Input::Enter), "start.04"),
        (Some(Input::Tab), "start.05"),
        (Some(Input::Esc), "start.06"),
    ];
    for (input, name) in steps {
        if let Some(i) = input {
            assert_eq!(p.handle(i.clone(), area()), None);
        }
        assert_screen(&screen(&mut p), &node(name), name);
    }
    p.handle(Input::Char('b'), area());
    p.handle(Input::Char('u'), area());
    assert_screen(&screen(&mut p), &node("start.07"), "start.07");
    p.handle(Input::Backspace, area());
    p.handle(Input::Backspace, area());
    assert_screen(&screen(&mut p), &node("start.08"), "start.08");
    assert_eq!(
        p.handle(Input::Esc, area()),
        Some(None),
        "Esc on main quits"
    );
}

#[test]
fn task_picker_mouse_click_opens_category_like_node() {
    let mut p = TaskPicker::new(parsed(), recents(), W);
    screen(&mut p);
    // Node capture: SGR click at 1-based row 16 (the "Build" category)
    assert_eq!(p.handle(Input::Click(15), area()), None);
    assert_screen(&screen(&mut p), &node("click.01"), "click.01");
    // second click (row 8, 1-based) selects the first task
    assert_eq!(
        p.handle(Input::Click(7), area()),
        Some(Some("build".into()))
    );
}

#[test]
fn menu_matches_node_screens() {
    let mut m = Menu::new(default_items());
    assert_screen(&screen(&mut m), &node("menu.00"), "menu.00");
    m.handle(Input::Down, area());
    assert_screen(&screen(&mut m), &node("menu.01"), "menu.01");
    m.handle(Input::Down, area());
    assert_screen(&screen(&mut m), &node("menu.02"), "menu.02");
    assert_eq!(m.handle(Input::Enter, area()), Some(Some("list".into())));
    m.handle(Input::Up, area());
    m.handle(Input::Up, area());
    m.handle(Input::Up, area());
    assert_eq!(m.idx, default_items().len() - 1, "wraps around");
    // scrolled to the bottom: last item box is fully visible
    assert!(screen(&mut m).contains("greet"));
    assert_eq!(m.handle(Input::Esc, area()), Some(None));
}

#[test]
fn filter_and_selection_logic() {
    let p = parsed();
    let main = build_main(&p, &recents(), W);
    assert_eq!(main[0].kind, Kind::Section);
    assert_eq!(first_sel(&main), 1);
    let f = filter_list(&main, "BU");
    let labels: Vec<_> = f.iter().map(|i| i.label.as_str()).collect();
    assert_eq!(labels, ["  ★ Recent", "build", "  ⬡ Categories", "Build"]);
    // wrap-around skips sections/gaps
    assert_eq!(next_sel(&f, 1, -1), 3);
    assert_eq!(next_sel(&f, 3, 1), 1);
    assert!(filter_list(&main, "zzz").is_empty());
}

#[test]
fn autocomplete_filter_scroll_click() {
    let items: Vec<AcItem> = (0..40)
        .map(|i| AcItem::from_opt(&format!("task{i}   ~   desc {i}")))
        .collect();
    let mut a = AutoComplete::new(items, "Choose task to run");
    let s = screen(&mut a);
    assert!(s.contains(" Choose task to run ") && s.contains("Esc: cancel") && s.contains("›  █"));
    assert!(s.contains("  ↓  ") && !s.contains("  ↑  "));
    for _ in 0..20 {
        a.handle(Input::Down, area());
    }
    assert_eq!(a.idx, 20);
    assert_eq!(a.scroll, 20 + 1 - AutoComplete::max_rows(H));
    assert!(screen(&mut a).contains("  ↑  "));
    a.handle(Input::Char('3'), area());
    assert_eq!((a.idx, a.scroll), (0, 0));
    assert_eq!(
        a.filtered()
            .iter()
            .map(|i| i.value.clone())
            .collect::<Vec<_>>(),
        [
            "task3", "task13", "task23", "task30", "task31", "task32", "task33", "task34",
            "task35", "task36", "task37", "task38", "task39"
        ]
    );
    // click on the 2nd visible row (border 1 + header/divider/query/margin 4)
    assert_eq!(
        a.handle(Input::Click(6), area()),
        Some(Some(a.filtered()[1].clone()))
    );
    a.handle(Input::Char('x'), area());
    assert!(screen(&mut a).contains(" no matches "));
    assert_eq!(
        a.handle(Input::Enter, area()),
        None,
        "Enter with no match does nothing"
    );
    assert_eq!(a.handle(Input::CtrlC, area()), Some(None));
}

#[test]
fn keys_map_like_ink() {
    use fsr::ui::from_event;
    use ratatui::crossterm::event::{
        Event, KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
    };
    let k = |c, m| from_event(Event::Key(KeyEvent::new(c, m)));
    assert_eq!(k(KeyCode::Char('c'), KeyModifiers::CONTROL), Input::CtrlC);
    assert_eq!(
        k(KeyCode::Char('q'), KeyModifiers::NONE),
        Input::Char('q'),
        "q types (Node shows 'q: quit' but q filters)"
    );
    assert_eq!(k(KeyCode::Delete, KeyModifiers::NONE), Input::Backspace);
    let m = |kind| {
        from_event(Event::Mouse(MouseEvent {
            kind,
            column: 3,
            row: 9,
            modifiers: KeyModifiers::NONE,
        }))
    };
    assert_eq!(m(MouseEventKind::Down(MouseButton::Left)), Input::Click(9));
    assert_eq!(m(MouseEventKind::Down(MouseButton::Right)), Input::Other);
    assert_eq!(m(MouseEventKind::ScrollDown), Input::ScrollDown);
}

/// Regression: a fresh Terminal over a screen that still shows a previous
/// picker only wrote changed cells, so old text showed through the new frame.
#[test]
fn new_picker_over_old_screen_leaves_no_stale_cells() {
    let mut backend = TestBackend::new(W, H);
    // Previous picker (the command menu) left on screen.
    {
        let mut old = Terminal::new(backend.clone()).unwrap();
        let mut m = Menu::new(default_items());
        old.draw(|f| {
            let a = f.area();
            m.render(a, f.buffer_mut())
        })
        .unwrap();
        backend = old.backend().clone();
    }
    let render_new = |backend: TestBackend, reset: bool| {
        let mut t = Terminal::new(backend).unwrap();
        if reset {
            fsr::ui::reset_viewport(&mut t).unwrap();
        }
        let mut p = TaskPicker::new(parsed(), recents(), W);
        t.draw(|f| {
            let a = f.area();
            p.render(a, f.buffer_mut())
        })
        .unwrap();
        let buf = t.backend().buffer().clone();
        (0..H)
            .map(|y| {
                (0..W)
                    .map(|x| buf[(x, y)].symbol().to_string())
                    .collect::<String>()
            })
            .collect::<Vec<_>>()
            .join("\n")
    };
    let stale = render_new(backend.clone(), false);
    assert!(
        stale.contains("Choose a category then a task"),
        "test should reproduce the bug without reset"
    );
    let clean = render_new(backend, true);
    assert!(
        !clean.contains("Choose a category then a task")
            && !clean.contains("FSR Commands")
            && !clean.contains("┌")
    );
    assert!(clean.contains("FSR Script Runner"));
}

// ---- command menu: type to filter ----

fn menu_names(m: &Menu) -> Vec<String> {
    m.filtered()
        .iter()
        .map(|&i| m.items[i].name.clone())
        .collect()
}

fn selected(m: &Menu) -> Option<String> {
    m.filtered().get(m.idx).map(|&i| m.items[i].name.clone())
}

fn type_str(m: &mut Menu, s: &str) {
    for c in s.chars() {
        assert_eq!(m.handle(Input::Char(c), area()), None);
    }
}

fn typed(s: &str) -> Menu {
    let mut m = Menu::new(default_items());
    type_str(&mut m, s);
    m
}

#[test]
fn menu_typing_filters_and_enter_selects() {
    let mut m = typed("enc");
    assert_eq!(menu_names(&m), ["encryption"]);
    assert_eq!(
        m.handle(Input::Enter, area()),
        Some(Some("encryption".into()))
    );
}

#[test]
fn menu_filters_by_description() {
    let mut m = typed("diagnostics");
    assert_eq!(menu_names(&m), ["doctor"]);
    assert_eq!(m.handle(Input::Enter, area()), Some(Some("doctor".into())));
}

#[test]
fn menu_fuzzy_only_query_finds_item() {
    // "upgd" is not a substring of any name or message.
    let mut m = typed("upgd");
    assert_eq!(menu_names(&m)[0], "upgrade");
    assert_eq!(m.handle(Input::Enter, area()), Some(Some("upgrade".into())));
}

#[test]
fn menu_backspace_widens_and_reselects_first() {
    let mut m = typed("run");
    m.handle(Input::Down, area());
    assert_ne!(m.idx, 0);
    let narrow = menu_names(&m).len();
    m.handle(Input::Char('-'), area());
    assert!(menu_names(&m).len() < narrow);
    m.handle(Input::Backspace, area());
    assert_eq!(menu_names(&m).len(), narrow);
    assert_eq!(m.idx, 0);
    // Empty query: Backspace is a no-op and keeps the selection.
    let mut e = Menu::new(default_items());
    e.handle(Input::Down, area());
    e.handle(Input::Down, area());
    assert_eq!(e.handle(Input::Backspace, area()), None);
    assert_eq!(e.query, "");
    assert_eq!(e.idx, 2);
    assert_eq!(e.filtered().len(), e.items.len());
}

#[test]
fn menu_tab_completes_and_keeps_selection() {
    let mut m = typed("run");
    let first = selected(&m).unwrap();
    assert_eq!(m.handle(Input::Tab, area()), None);
    assert_eq!(m.query, first);
    assert_eq!(selected(&m), Some(first));

    let mut m = typed("run");
    m.handle(Input::Down, area());
    let second = selected(&m).unwrap();
    m.handle(Input::Tab, area());
    assert_eq!(m.query, second);
    assert_eq!(selected(&m), Some(second));
}

#[test]
fn menu_esc_clears_then_cancels() {
    let mut m = typed("enc");
    assert_eq!(m.handle(Input::Esc, area()), None);
    assert_eq!(m.query, "");
    assert_eq!(m.idx, 0);
    assert_eq!(m.filtered().len(), m.items.len());
    assert_eq!(m.handle(Input::Esc, area()), Some(None));
    let mut m = typed("enc");
    assert_eq!(m.handle(Input::CtrlC, area()), Some(None));
}

#[test]
fn menu_no_matches() {
    let mut m = typed("zzzqqq");
    assert!(menu_names(&m).is_empty());
    assert_eq!(m.handle(Input::Enter, area()), None);
    let s = screen(&mut m);
    assert!(s.contains("no matches"), "{s}");
    assert!(!s.contains('╭') || s.matches('╭').count() == 1, "{s}");
    assert!(!s.contains('┌'));
    for i in [
        Input::Down,
        Input::Up,
        Input::ScrollDown,
        Input::ScrollUp,
        Input::Tab,
    ] {
        assert_eq!(m.handle(i, area()), None);
    }
    assert_eq!(m.handle(Input::Click(5), area()), None);
}

#[test]
fn menu_navigation_wraps_inside_filtered_list() {
    let mut m = typed("run");
    let n = menu_names(&m).len();
    assert!(n >= 3);
    m.handle(Input::Up, area());
    assert_eq!(m.idx, n - 1);
    m.handle(Input::Down, area());
    assert_eq!(m.idx, 0);
    m.handle(Input::ScrollUp, area());
    assert_eq!(m.idx, n - 1);
    m.handle(Input::ScrollDown, area());
    assert_eq!(m.idx, 0);
}

#[test]
fn menu_click_selects_filtered_item() {
    let mut m = typed("run");
    let names = menu_names(&m);
    let want = names.iter().position(|n| n == "run-s").unwrap();
    let scr = screen(&mut m);
    let row = scr
        .lines()
        .position(|l| l.contains("│ run-s  "))
        .expect("run-s box on screen") as u16;
    assert!(want > 0);
    assert_eq!(
        m.handle(Input::Click(row), area()),
        Some(Some("run-s".into()))
    );
}

#[test]
fn menu_header_shows_query_ghost_and_hint() {
    let mut m = typed("enc");
    let row2 = screen(&mut m).lines().nth(2).unwrap().to_string();
    assert!(row2.contains("FSR Commands  › enc█ryption"), "{row2}");
    assert!(row2.contains("Esc: clear"), "{row2}");
    assert!(!row2.contains("Esc: cancel"));

    let mut m = typed("diagnostics");
    let row2 = screen(&mut m).lines().nth(2).unwrap().to_string();
    assert!(row2.contains("› diagnostics█"), "{row2}");
    assert!(!row2.contains("doctor"), "{row2}");

    // case-insensitive prefix still ghosts
    let mut m = typed("ENC");
    let row2 = screen(&mut m).lines().nth(2).unwrap().to_string();
    assert!(row2.contains("› ENC█ryption"), "{row2}");

    let mut m = Menu::new(default_items());
    let row2 = screen(&mut m).lines().nth(2).unwrap().to_string();
    assert!(
        row2.contains("Esc: cancel") && !row2.contains('›'),
        "{row2}"
    );
}

#[test]
fn menu_footer_has_filter_hints() {
    let mut m = Menu::new(default_items());
    let s = screen(&mut m);
    assert!(
        s.contains("↑↓ navigate  ↵  select  type  filter  ⇥  complete  mouse  click"),
        "{s}"
    );
}

#[test]
fn menu_filters_appended_plugin_items() {
    use fsr::ui::menu::MenuItem;
    let mut items = default_items();
    items.push(MenuItem {
        name: "plugin:deployment".into(),
        message: "Deploy things".into(),
    });
    let mut m = Menu::new(items);
    type_str(&mut m, "plugin:dep");
    assert_eq!(menu_names(&m), ["plugin:deployment"]);
    assert_eq!(
        m.handle(Input::Enter, area()),
        Some(Some("plugin:deployment".into()))
    );
}

#[test]
fn menu_renders_at_any_size_with_any_query() {
    let long = "x".repeat(80);
    let wide = "日本語🙂é".to_string();
    for q in ["", "enc", long.as_str(), wide.as_str()] {
        for (w, h) in [(1, 1), (10, 5), (24, 10), (30, 12), (100, 30), (200, 60)] {
            let mut m = typed(q);
            let mut t = Terminal::new(TestBackend::new(w, h)).unwrap();
            t.draw(|f| {
                let a = f.area();
                m.render(a, f.buffer_mut())
            })
            .unwrap();
        }
    }
    // a query that matches long text and a ghost near the right edge
    let mut m = typed("encryptio");
    let mut t = Terminal::new(TestBackend::new(24, 10)).unwrap();
    t.draw(|f| {
        let a = f.area();
        m.render(a, f.buffer_mut())
    })
    .unwrap();
}
