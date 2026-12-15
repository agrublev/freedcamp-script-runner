//! Key mapping and terminal-reuse tests (the search list is tested in
//! tests/ui_search_list.rs). The bare `fsr` menu and `fsr start` are the alexa-style dashboard:
//! their tests live in tests/ui_menu.rs, tests/ui_task_picker.rs and
//! tests/ui_dashboard*.rs (snapshots in ui_snapshots/v2).
use fsr::ui::menu::{Menu, MenuContext, default_items};
use fsr::ui::task_picker::TaskPicker;
use fsr::ui::{Input, Picker};
use ratatui::{Terminal, backend::TestBackend};
use std::path::Path;

const W: u16 = 100;
const H: u16 = 30;

fn parsed() -> fsr::parse::Parsed {
    let md = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/ui_snapshots/fscripts.md"),
    )
    .unwrap();
    fsr::parse::parse(fsr::parse::strip_toc(&md))
}

#[test]
fn keys_map_from_terminal_events() {
    use fsr::ui::from_event;
    use ratatui::crossterm::event::{
        Event, KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
    };
    let k = |c, m| from_event(Event::Key(KeyEvent::new(c, m)));
    assert_eq!(k(KeyCode::Char('c'), KeyModifiers::CONTROL), Input::CtrlC);
    assert_eq!(
        k(KeyCode::Char('q'), KeyModifiers::NONE),
        Input::Char('q'),
        "q maps to Char('q'): the dashboard treats it as quit, search mode types it"
    );
    assert_eq!(k(KeyCode::Delete, KeyModifiers::NONE), Input::Backspace);
    assert_eq!(k(KeyCode::Char('u'), KeyModifiers::CONTROL), Input::CtrlU);
    assert_eq!(k(KeyCode::Char('u'), KeyModifiers::NONE), Input::Char('u'));
    assert_eq!(k(KeyCode::Char('x'), KeyModifiers::CONTROL), Input::Other);
    assert_eq!(k(KeyCode::Left, KeyModifiers::NONE), Input::Left);
    assert_eq!(k(KeyCode::Right, KeyModifiers::NONE), Input::Right);
    assert_eq!(k(KeyCode::PageUp, KeyModifiers::NONE), Input::PageUp);
    assert_eq!(k(KeyCode::PageDown, KeyModifiers::NONE), Input::PageDown);
    assert_eq!(k(KeyCode::Home, KeyModifiers::NONE), Input::Home);
    assert_eq!(k(KeyCode::End, KeyModifiers::NONE), Input::End);
    assert_eq!(k(KeyCode::Char('/'), KeyModifiers::NONE), Input::Char('/'));
    assert_eq!(k(KeyCode::Char('?'), KeyModifiers::SHIFT), Input::Char('?'));
    assert_eq!(k(KeyCode::Char('S'), KeyModifiers::SHIFT), Input::Char('S'));
    let m = |kind| {
        from_event(Event::Mouse(MouseEvent {
            kind,
            column: 3,
            row: 9,
            modifiers: KeyModifiers::NONE,
        }))
    };
    assert_eq!(
        m(MouseEventKind::Down(MouseButton::Left)),
        Input::Click { col: 3, row: 9 }
    );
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
        let mut m = Menu::new(default_items(), &MenuContext::default());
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
        let mut p = TaskPicker::new(&parsed(), &[], &MenuContext::default());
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
        stale.contains("runs a task directly"),
        "test should reproduce the bug without reset"
    );
    let clean = render_new(backend, true);
    assert!(!clean.contains("runs a task directly") && !clean.contains("Choose a category"));
    assert!(clean.contains("FSR SCRIPT RUNNER") && clean.contains("Last run: —"));
}
