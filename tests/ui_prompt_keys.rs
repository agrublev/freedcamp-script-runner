//! Prompt screen state machines (PROMPTS-SPEC §1, §3): every key of every
//! kind, defaults, empty-submit rejection, Back vs Quit, hotkeys and digits,
//! toggle-all, cursor movement over wide / combining characters,
//! horizontal scroll and detail scroll.
mod common;

use common::prompt::*;
use common::*;
use fsr::ui::chrome::Severity;
use fsr::ui::nav::Cancel;
use fsr::ui::prompt::{
    App, Choice, Confirm, ConfirmScreen, MultiScreen, SelectScreen, Text, TextScreen, receipt,
};
use fsr::ui::{Input, Picker};
use ratatui::layout::Rect;

const A: Rect = Rect::new(0, 0, 100, 30);

fn press<P: Picker>(p: &mut P, keys: &[Input]) -> Option<Option<P::Out>> {
    let mut last = None;
    for k in keys {
        last = p.handle(k.clone(), A);
        if last.is_some() {
            break;
        }
    }
    last
}

fn chars(s: &str) -> Vec<Input> {
    s.chars().map(Input::Char).collect()
}

// ---------- select ----------

#[test]
fn select_moves_with_wrap_home_end_and_wheel() {
    let mut s = select_with(TC);
    assert_eq!(s.selected(), 0);
    press(&mut s, &[Input::Up]);
    assert_eq!(s.selected(), 1, "wraps to the last");
    press(&mut s, &[Input::Down]);
    assert_eq!(s.selected(), 0, "wraps to the first");
    press(&mut s, &[Input::ScrollDown, Input::End, Input::Home]);
    assert_eq!(s.selected(), 0);
    press(&mut s, &[Input::ScrollDown]);
    assert_eq!(s.selected(), 1);
    press(&mut s, &[Input::ScrollUp]);
    assert_eq!(s.selected(), 0);
}

#[test]
fn select_enter_digits_and_hotkeys_choose() {
    assert_eq!(press(&mut select_with(TC), &[Input::Enter]), Some(Some(0)));
    assert_eq!(
        press(&mut select_with(TC), &[Input::Down, Input::Enter]),
        Some(Some(1))
    );
    assert_eq!(press(&mut select_with(TC), &chars("2")), Some(Some(1)));
    assert_eq!(press(&mut select_with(TC), &chars("1")), Some(Some(0)));
    assert_eq!(press(&mut select_with(TC), &chars("d")), Some(Some(1)));
    assert_eq!(press(&mut select_with(TC), &chars("e")), Some(Some(0)));
}

#[test]
fn select_unassigned_keys_warn_and_stay() {
    let mut s = select_with(TC);
    assert_eq!(press(&mut s, &chars("9")), None);
    assert_eq!(s.status().severity, Severity::Warn);
    assert_eq!(press(&mut s, &chars("0")), None);
    let mut s = select_with(TC);
    assert_eq!(press(&mut s, &chars("z")), None);
    assert_eq!(s.status().severity, Severity::Warn);
    assert!(s.status().text.contains("\"z\""));
}

#[test]
fn select_cancel_kinds() {
    let mut s = select_with(TC);
    assert_eq!(press(&mut s, &[Input::Esc]), Some(None));
    assert_eq!(s.cancel(), Cancel::Quit, "Esc without back quits");
    let back = || SelectScreen::new(app().back(true), "Q?", choices(), 0);
    let mut s = back();
    assert_eq!(press(&mut s, &[Input::Esc]), Some(None));
    assert_eq!(s.cancel(), Cancel::Back);
    let mut s = back();
    assert_eq!(press(&mut s, &chars("q")), Some(None));
    assert_eq!(s.cancel(), Cancel::Quit, "q quits even from the menu");
    let mut s = back();
    assert_eq!(press(&mut s, &[Input::CtrlC]), Some(None));
    assert_eq!(s.cancel(), Cancel::Quit);
}

#[test]
fn select_sanitizes_hotkeys_and_clamps_default() {
    let c = vec![
        Choice::new("a").hotkey('q'),
        Choice::new("b").hotkey('3'),
        Choice::new("c").hotkey('x'),
        Choice::new("d").hotkey('x'),
    ];
    let s = SelectScreen::new(app(), "Q?", c, 99);
    let keys: Vec<_> = s.choices().iter().map(|c| c.hotkey).collect();
    assert_eq!(keys, [None, None, Some('x'), None]);
    assert_eq!(s.selected(), 3);
    let mut s = SelectScreen::new(app(), "Q?", vec![], 0);
    assert_eq!(press(&mut s, &[Input::Enter, Input::Down]), None);
    render_text(&mut s, 60, 20);
}

#[test]
fn select_click_chooses_the_row_under_the_mouse() {
    let mut s = select_with(TC);
    let buf = render(&mut s, 100, 30);
    let (x, y) = find(&buf, "decrypt").unwrap();
    assert_eq!(s.handle(Input::Click { col: x, row: y }, A), Some(Some(1)));
    let mut s = select_with(TC);
    assert_eq!(s.handle(Input::Click { col: 1, row: 1 }, A), None);
}

#[test]
fn select_bar_is_built_from_the_key_table() {
    let mut s = select_with(TC);
    let t = render_text(&mut s, 100, 30);
    for k in s.keys().iter().filter(|k| !k.bar.is_empty()) {
        assert!(t.contains(&format!("[{}] {}", k.key, k.bar)), "{}", k.key);
    }
}

// ---------- confirm ----------

#[test]
fn confirm_letters_answer_in_any_case() {
    for (k, want) in [('y', true), ('Y', true), ('n', false), ('N', false)] {
        assert_eq!(
            press(&mut confirm_with(TC), &[Input::Char(k)]),
            Some(Some(want))
        );
    }
}

#[test]
fn confirm_default_highlight_switch_and_enter() {
    let mut c = confirm_with(TC);
    assert!(!c.highlighted_yes());
    for k in [Input::Left, Input::Right, Input::Tab] {
        let before = c.highlighted_yes();
        press(&mut c, &[k]);
        assert_ne!(c.highlighted_yes(), before);
    }
    assert_eq!(press(&mut c, &[Input::Enter]), Some(Some(true)));
    let mut c = ConfirmScreen::new(app(), Confirm::new("Go?"));
    assert!(c.highlighted_yes(), "default Yes");
    assert_eq!(press(&mut c, &[Input::Enter]), Some(Some(true)));
}

#[test]
fn danger_confirm_defaults_to_no_and_esc_answers_no() {
    let mut c = danger_with(TC);
    assert!(!c.highlighted_yes());
    assert_eq!(press(&mut c, &[Input::Enter]), Some(Some(false)));
    assert_eq!(
        press(&mut danger_with(TC), &[Input::Esc]),
        Some(Some(false))
    );
}

#[test]
fn confirm_cancel_kinds_and_unknown_keys() {
    let mut c = confirm_with(TC);
    assert_eq!(press(&mut c, &[Input::Esc]), Some(None));
    assert_eq!(c.cancel(), Cancel::Quit);
    let mut c = ConfirmScreen::new(app().back(true), confirm_spec());
    assert_eq!(press(&mut c, &[Input::Esc]), Some(None));
    assert_eq!(c.cancel(), Cancel::Back);
    let mut c = ConfirmScreen::new(app().back(true), confirm_spec());
    assert_eq!(press(&mut c, &chars("q")), Some(None));
    assert_eq!(c.cancel(), Cancel::Quit);
    let mut c = ConfirmScreen::new(app().back(true), confirm_spec());
    assert_eq!(press(&mut c, &[Input::CtrlC]), Some(None));
    assert_eq!(c.cancel(), Cancel::Quit);
    let mut c = confirm_with(TC);
    assert_eq!(press(&mut c, &chars("z")), None);
    assert_eq!(c.status().severity, Severity::Warn);
}

fn long_confirm() -> ConfirmScreen {
    let lines: Vec<String> = (1..=30).map(|i| format!("commit {i}: message")).collect();
    ConfirmScreen::new(app(), Confirm::new("Proceed?").detail(lines))
}

#[test]
fn confirm_detail_scrolls_with_markers() {
    let mut c = long_confirm();
    let t = render_text(&mut c, 100, 30);
    assert!(t.contains("↓ ") && !t.contains("↑ "), "{t}");
    assert!(t.contains("[↑↓] Scroll"), "{t}");
    press(&mut c, &[Input::Down, Input::Down]);
    assert_eq!(c.scroll(), 2);
    let t = render_text(&mut c, 100, 30);
    assert!(t.contains("↑ 2 more") && t.contains("commit 3:"), "{t}");
    press(&mut c, &[Input::Up]);
    assert_eq!(c.scroll(), 1);
    press(&mut c, &[Input::PageDown, Input::PageDown, Input::PageDown]);
    let t = render_text(&mut c, 100, 30);
    assert!(t.contains("commit 30:") && !t.contains("↓ "), "{t}");
    press(&mut c, &[Input::PageUp, Input::PageUp, Input::PageUp]);
    assert_eq!(c.scroll(), 0);
    // short detail: no scroll key, the arrows change nothing
    let mut c = confirm_with(TC);
    assert!(!render_text(&mut c, 100, 30).contains("Scroll"));
    press(&mut c, &[Input::Down]);
    assert_eq!(c.scroll(), 0);
}

#[test]
fn confirm_click_on_buttons() {
    let mut c = confirm_with(TC);
    let buf = render(&mut c, 100, 30);
    // the button row comes before the shortcut bar, so `find` hits it first
    let (yx, y) = find(&buf, "[y] Yes").unwrap();
    assert_eq!(
        c.handle(Input::Click { col: yx, row: y }, A),
        Some(Some(true))
    );
    let (nx, ny) = find(&buf, "▸ [n] No").unwrap();
    assert_eq!(ny, y);
    assert_eq!(
        c.handle(
            Input::Click {
                col: nx + 3,
                row: y
            },
            A
        ),
        Some(Some(false))
    );
    assert_eq!(
        c.handle(
            Input::Click {
                col: nx + 30,
                row: y
            },
            A
        ),
        None
    );
}

// ---------- text ----------

#[test]
fn text_default_is_prefilled_and_letters_type() {
    let mut t = text_with(TC);
    assert_eq!((t.value(), t.cursor()), ("./dist", 6));
    press(&mut t, &chars("/qy?"));
    assert_eq!(t.value(), "./dist/qy?");
    assert_eq!(
        press(&mut t, &[Input::Enter])
            .flatten()
            .map(|v| v.to_string()),
        Some("./dist/qy?".into())
    );
}

#[test]
fn text_cursor_moves_and_edits() {
    let mut t = TextScreen::new(app(), Text::new("Name"));
    press(&mut t, &chars("abc"));
    press(&mut t, &[Input::Left, Input::Left]);
    assert_eq!(t.cursor(), 1);
    press(&mut t, &chars("X"));
    assert_eq!(t.value(), "aXbc");
    press(&mut t, &[Input::Backspace]);
    assert_eq!((t.value(), t.cursor()), ("abc", 1));
    press(&mut t, &[Input::Home, Input::Backspace]);
    assert_eq!((t.value(), t.cursor()), ("abc", 0));
    press(&mut t, &[Input::End]);
    assert_eq!(t.cursor(), 3);
    press(&mut t, &[Input::Right]);
    assert_eq!(t.cursor(), 3, "Right stops at the end");
    press(&mut t, &[Input::Home, Input::Left]);
    assert_eq!(t.cursor(), 0, "Left stops at the start");
    press(&mut t, &[Input::CtrlU]);
    assert_eq!((t.value(), t.cursor()), ("", 0));
}

#[test]
fn text_wide_and_combining_characters() {
    let mut t = TextScreen::new(app(), Text::new("Name"));
    press(&mut t, &chars("漢字"));
    assert_eq!(t.cursor(), 2);
    press(&mut t, &chars("e\u{301}"));
    assert_eq!(
        t.cursor(),
        3,
        "a combining mark joins the character before it"
    );
    press(&mut t, &[Input::Left]);
    assert_eq!(t.cursor(), 2);
    press(&mut t, &[Input::Right, Input::Backspace]);
    assert_eq!(t.value(), "漢字", "Backspace removes the base and its mark");
    press(&mut t, &[Input::Home, Input::Right]);
    press(&mut t, &chars("🎉"));
    assert_eq!((t.value(), t.cursor()), ("漢🎉字", 2));
    let txt = render_text(&mut t, 100, 30);
    assert!(txt.contains("❯ 漢🎉字"), "{txt}");
}

#[test]
fn text_scrolls_horizontally_to_keep_the_cursor_visible() {
    let long: String = (0..120)
        .map(|i| char::from(b'a' + (i % 26) as u8))
        .collect();
    let mut t = TextScreen::new(app(), Text::new("Name").default(long.clone()));
    let buf = render(&mut t, 60, 20);
    let row = lines(&buf).into_iter().find(|l| l.contains('❯')).unwrap();
    assert!(
        row.contains("❯ …") && row.contains(&format!("{}█", &long[110..])),
        "{row}"
    );
    press(&mut t, &[Input::Home]);
    let buf = render(&mut t, 60, 20);
    let row = lines(&buf).into_iter().find(|l| l.contains('❯')).unwrap();
    assert!(row.contains(&format!("❯ {}", &long[..40])), "{row}");
    assert_frame_geometry(&buf);
}

#[test]
fn text_empty_submit_rules() {
    let mut t = TextScreen::new(app(), Text::new("Commit message"));
    assert_eq!(press(&mut t, &[Input::Enter]), None);
    assert_eq!(t.status().text, "Type a value first");
    assert_eq!(t.status().severity, Severity::Warn);
    let mut t = TextScreen::new(app(), Text::new("Describe").allow_empty(true));
    assert_eq!(
        press(&mut t, &[Input::Enter])
            .flatten()
            .map(|v| v.to_string()),
        Some(String::new())
    );
}

#[test]
fn text_esc_variants() {
    let mut t = text_with(TC);
    assert_eq!(press(&mut t, &[Input::Esc]), Some(None));
    assert_eq!(t.cancel(), Cancel::Quit);
    let mut t = TextScreen::new(app().back(true), text_spec());
    assert_eq!(press(&mut t, &[Input::Esc]), Some(None));
    assert_eq!(t.cancel(), Cancel::Back);
    let mut t = TextScreen::new(app().back(true), text_spec());
    assert_eq!(press(&mut t, &[Input::CtrlC]), Some(None));
    assert_eq!(t.cancel(), Cancel::Quit);
    let mut t = TextScreen::new(app(), Text::new("Describe").esc_skip());
    press(&mut t, &chars("draft"));
    let out = press(&mut t, &[Input::Esc])
        .flatten()
        .map(|v| v.to_string());
    assert_eq!(out, Some(String::new()), "Esc skips with an empty value");
    assert!(
        render_text(
            &mut TextScreen::new(app(), Text::new("D").esc_skip()),
            100,
            30
        )
        .contains("[Esc] Skip")
    );
}

// ---------- multi ----------

#[test]
fn multi_toggle_move_and_confirm() {
    let mut m = multi_with(TC);
    assert_eq!(m.checked(), [1, 2]);
    press(&mut m, &chars(" "));
    assert_eq!(m.checked(), [0, 1, 2]);
    press(&mut m, &[Input::Up]);
    assert_eq!(m.selected(), 4, "wraps");
    press(&mut m, &[Input::Down, Input::End]);
    assert_eq!(m.selected(), 4);
    press(&mut m, &[Input::Home, Input::PageDown]);
    assert_eq!(m.selected(), 4);
    press(&mut m, &[Input::PageUp]);
    assert_eq!(m.selected(), 0);
    press(&mut m, &chars("a"));
    assert_eq!(m.checked(), [0, 1, 2, 3, 4]);
    press(&mut m, &chars("a"));
    assert!(
        m.checked().is_empty(),
        "a unchecks all when all are checked"
    );
    press(&mut m, &chars("a"));
    assert_eq!(
        press(&mut m, &[Input::Enter]),
        Some(Some(vec![0, 1, 2, 3, 4]))
    );
    let mut m = MultiScreen::new(app(), "Q", multi_items(), &[]);
    assert_eq!(press(&mut m, &[Input::Enter]), Some(Some(vec![])));
}

#[test]
fn multi_cancel_kinds_click_and_bad_preselection() {
    let mut m = multi_with(TC);
    assert_eq!(press(&mut m, &[Input::Esc]), Some(None));
    assert_eq!(m.cancel(), Cancel::Quit);
    let mut m = MultiScreen::new(app().back(true), "Q", multi_items(), &[]);
    assert_eq!(press(&mut m, &[Input::Esc]), Some(None));
    assert_eq!(m.cancel(), Cancel::Back);
    let mut m = MultiScreen::new(app().back(true), "Q", multi_items(), &[]);
    assert_eq!(press(&mut m, &chars("q")), Some(None));
    assert_eq!(m.cancel(), Cancel::Quit);
    let mut m = multi_with(TC);
    assert_eq!(press(&mut m, &chars("z")), None);
    assert_eq!(m.status().severity, Severity::Warn);
    let buf = render(&mut m, 100, 30);
    let (x, y) = find(&buf, "docs/guide.md").unwrap();
    assert_eq!(m.handle(Input::Click { col: x, row: y }, A), None);
    assert_eq!((m.selected(), m.checked()), (3, vec![1, 2, 3]));
    let m = MultiScreen::new(app(), "Q", multi_items(), &[9, 0]);
    assert_eq!(m.checked(), [0]);
}

#[test]
fn multi_title_counts_selected() {
    let t = render_text(&mut multi_with(TC), 100, 30);
    assert!(t.contains("2/5 selected"), "{t}");
}

// ---------- receipts and no terminal ----------

#[test]
fn receipts_and_no_terminal_error() {
    assert_eq!(
        receipt::line("Which direction?", "encrypt"),
        "✓ Which direction? · encrypt"
    );
    assert_eq!(receipt::HIDDEN, "(hidden)");
    let app = App::new("Encryption").no_tty("Pass encrypt or decrypt as an argument.");
    let e = fsr::ui::prompt::no_terminal_error(&app, "Which direction?").to_string();
    assert!(
        e.contains("Which direction?") && e.contains("Pass encrypt or decrypt"),
        "{e}"
    );
    let e = fsr::ui::prompt::no_terminal_error(&App::new("X"), "Q").to_string();
    assert!(e.ends_with("(stdin and stdout)."), "{e}");
}

#[test]
fn app_defaults() {
    let a = App::new("Self-update");
    assert_eq!(a.command, "fsr self-update");
    assert!(!a.back);
    assert_eq!(a.esc, "Cancel");
}
