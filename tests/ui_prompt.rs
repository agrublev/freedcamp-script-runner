//! Prompt screens (PROMPTS-SPEC §1, §3): snapshots of every kind, frame
//! geometry, the no-panic sweep and the secret-never-rendered guarantee.
mod common;

use common::prompt::*;
use common::*;
use fsr::ui::prompt::{SelectScreen, Text, TextScreen, receipt};
use fsr::ui::theme::{ColorLevel, Theme};
use fsr::ui::{Input, Picker};
use ratatui::layout::Rect;

const SIZES: [(u16, u16); 3] = [(100, 30), (80, 24), (60, 20)];

fn snap<P: Picker>(name: &str, mut make: impl FnMut() -> P) {
    for (w, h) in SIZES {
        let mut p = make();
        let buf = render(&mut p, w, h);
        assert_frame_geometry(&buf);
        assert_snapshot(&format!("prompt_{name}_{w}x{h}"), &text(&buf));
    }
}

#[test]
fn snapshots_select() {
    snap("select", || select_with(TC));
}

#[test]
fn snapshots_confirm() {
    snap("confirm", || confirm_with(TC));
}

#[test]
fn snapshots_confirm_danger() {
    snap("confirm_danger", || danger_with(TC));
}

#[test]
fn snapshots_text() {
    snap("text", || text_with(TC));
}

#[test]
fn snapshots_secret_typed() {
    snap("secret", || secret_with(TC));
    for (w, h) in SIZES {
        let t = render_text(&mut secret_with(TC), w, h);
        let bullets = "•".repeat(FAKE_SECRET.chars().count());
        assert!(t.contains(&bullets), "{w}x{h}:\n{t}");
    }
}

#[test]
fn snapshots_multi() {
    snap("multi", || multi_with(TC));
}

#[test]
fn select_bar_follows_back_flag() {
    let t = render_text(&mut select_with(TC), 100, 30);
    assert!(
        t.contains("[Esc] Cancel") && !t.contains("[Esc] Back"),
        "{t}"
    );
    let mut p = SelectScreen::new(app().back(true), "Which direction?", choices(), 0);
    let t = render_text(&mut p, 100, 30);
    assert!(t.contains("[Esc] Back"), "{t}");
    let t = render_text(&mut danger_with(TC), 100, 30);
    assert!(t.contains("[Esc] No"), "{t}");
}

#[test]
fn footer_has_no_copy_hint_and_follows_selection() {
    let mut p = select_with(TC);
    let t = render_text(&mut p, 100, 30);
    assert!(
        t.contains("$ fsr encryption encrypt") && !t.contains("[y] Copy"),
        "{t}"
    );
    p.handle(Input::Down, Rect::new(0, 0, 100, 30));
    assert!(render_text(&mut p, 100, 30).contains("$ fsr encryption decrypt"));
    let t = render_text(&mut text_with(TC), 100, 30);
    assert!(t.contains("$ fsr plugin:deployment ./dist"), "{t}");
}

/// Long, wide and emoji text, and many rows, for the sweep.
fn stress_select(theme: Theme) -> SelectScreen {
    let mut c = choices();
    for i in 0..14 {
        c.push(
            fsr::ui::prompt::Choice::new(format!("very-long-choice-label-number-{i}-🔨-wide-漢字"))
                .icon("🧪")
                .summary("漢字 summary 🎉 ".repeat(8))
                .detail("detail ".repeat(60)),
        );
    }
    SelectScreen::new(
        app_with(theme).status("●".repeat(80)),
        "Q? ".repeat(40).trim(),
        c,
        9,
    )
}

fn stress_text(theme: Theme) -> TextScreen {
    let mut s = TextScreen::new(
        app_with(theme),
        Text::new("Name")
            .default("漢字🎉é\u{301}".repeat(30))
            .help("h ".repeat(200)),
    );
    s.handle(Input::Home, Rect::new(0, 0, 100, 30));
    s
}

/// Whether `n` (1..=max) is on the sampled grid: every small size, a
/// stride, and the largest.
fn sampled(n: u16, small: u16, stride: u16, max: u16) -> bool {
    n <= small || n.is_multiple_of(stride) || n == max
}

/// Every size 1x1..120x40 at TrueColor (geometry + no panic); a sampled grid
/// at the other levels (colour does not change the layout).
fn sweep<P: Picker>(name: &str, mut make: impl FnMut(Theme) -> P) {
    for level in LEVELS {
        let full = level == ColorLevel::TrueColor;
        let mut p = make(Theme::new(level));
        for w in (1..=120u16).filter(|&w| full || sampled(w, 12, 9, 120)) {
            for h in (1..=40u16).filter(|&h| full || sampled(h, 10, 7, 40)) {
                let buf = render_buf(&mut p, w, h);
                // geometry does not depend on the colour level: check it once
                if level != ColorLevel::TrueColor {
                } else if w >= 30 && h >= 8 {
                    assert_frame_geometry(&buf);
                } else if w >= 18 && h >= 1 {
                    assert!(text(&buf).contains("terminal too small"), "{name} {w}x{h}");
                }
                if level == ColorLevel::None {
                    assert_no_color(&buf);
                }
            }
            // keys at odd sizes must not panic either
            for k in [
                Input::Down,
                Input::End,
                Input::PageDown,
                Input::Click { col: w / 2, row: 9 },
            ] {
                let _ = make(Theme::new(level)).handle(k, Rect::new(0, 0, w, 40 - w % 39));
            }
        }
    }
}

#[test]
fn no_panic_select() {
    sweep("select", select_with);
}
#[test]
fn no_panic_select_stress() {
    sweep("select_stress", stress_select);
}
#[test]
fn no_panic_confirm() {
    sweep("confirm", confirm_with);
}
#[test]
fn no_panic_danger() {
    sweep("danger", danger_with);
}
#[test]
fn no_panic_text() {
    sweep("text", text_with);
}
#[test]
fn no_panic_text_stress() {
    sweep("text_stress", stress_text);
}
#[test]
fn no_panic_secret() {
    sweep("secret", secret_with);
}
#[test]
fn no_panic_multi() {
    sweep("multi", multi_with);
}

#[test]
fn secret_never_appears() {
    for level in LEVELS {
        let mut s = secret_with(Theme::new(level));
        for (w, h) in [(100, 30), (80, 24), (60, 20), (30, 8), (200, 10), (40, 40)] {
            let t = text(&render_buf(&mut s, w, h));
            assert!(!t.contains(FAKE_SECRET), "{level:?} {w}x{h}");
            assert!(!t.contains(&FAKE_SECRET[..6]), "{level:?} {w}x{h}");
        }
        let dbg = format!("{s:?}");
        assert!(
            !dbg.contains(FAKE_SECRET) && !dbg.contains(&FAKE_SECRET[..6]),
            "{dbg}"
        );
        // the receipt of a secret is built from the typed value itself
        let shown = receipt::answer(receipt::Answer::Secret(s.value()));
        assert_eq!(shown, receipt::HIDDEN);
        let r = receipt::styled(Theme::new(level), "Secret key", &shown);
        assert!(!r.contains(FAKE_SECRET) && !r.contains('•'), "{r}");
        // the value is still what was typed (and is returned on Enter)
        assert_eq!(s.value(), FAKE_SECRET);
        let out = s.handle(Input::Enter, Rect::new(0, 0, 100, 30));
        assert_eq!(
            out.flatten().as_deref().map(|v| v.as_str()),
            Some(FAKE_SECRET)
        );
        assert!(!s.status().text.contains(&FAKE_SECRET[..6]));
    }
}

#[test]
fn secret_rejects_empty_and_has_no_default() {
    let mut s = TextScreen::secret(app(), "Secret key", "");
    assert_eq!(s.value(), "");
    assert_eq!(s.handle(Input::Enter, Rect::new(0, 0, 100, 30)), None);
    assert_eq!(s.status().text, "Type a value first");
}

#[test]
fn no_color_level_sets_no_colour_and_marks_selection() {
    let buf = render(&mut select_with(Theme::new(ColorLevel::None)), 100, 30);
    assert_no_color(&buf);
    let (x, y) = find(&buf, "▸ 1").unwrap();
    let st = style_at(&buf, x + 4, y);
    assert!(st.add_modifier.contains(ratatui::style::Modifier::REVERSED));
}

#[test]
fn truecolor_selection_has_the_band() {
    let buf = render(&mut select_with(TC), 100, 30);
    let (x, y) = find(&buf, "▸ 1").unwrap();
    assert!(style_at(&buf, x + 6, y).bg.is_some());
}
