//! Prompt behaviour found in review: `q` / Ctrl+C vs Esc (the hard stop
//! that keeps a command from writing more files), long question titles,
//! the label column width and the text screen's empty-submit warning.
mod common;

use common::prompt::*;
use common::*;
use fsr::ui::chrome::Severity;
use fsr::ui::prompt::{self, Confirm, ConfirmScreen, Quit, Text, TextScreen, label_col};
use fsr::ui::{Input, Picker};
use ratatui::layout::Rect;

const A: Rect = Rect::new(0, 0, 100, 30);

// ---------- q / Ctrl+C are a hard stop, Esc is not ----------

#[test]
fn outcome_turns_a_quit_key_into_the_quit_error_only_without_back() {
    let e = prompt::outcome::<bool>(None, true, false, 0).unwrap_err();
    assert!(prompt::is_quit(&e));
    assert_eq!(e.downcast_ref::<Quit>(), Some(&Quit));
    // Esc (no quit key) stays a plain cancel
    assert!(
        prompt::outcome::<bool>(None, false, false, 0)
            .unwrap()
            .is_none()
    );
    // from the menu, q cancels softly (nothing changed yet)
    assert!(
        prompt::outcome::<bool>(None, true, true, 0)
            .unwrap()
            .is_none()
    );
    // a signal always stops
    for back in [false, true] {
        assert!(prompt::is_quit(
            &prompt::outcome::<bool>(None, false, back, 15).unwrap_err()
        ));
    }
    // an answer is never an error
    assert_eq!(
        prompt::outcome(Some(false), true, false, 2).unwrap(),
        Some(false)
    );
    assert!(!prompt::is_quit(&anyhow::anyhow!("other")));
}

#[test]
fn screens_tell_q_and_ctrl_c_from_esc() {
    let mut s = select_with(TC);
    assert_eq!(s.handle(Input::Char('q'), A), Some(None));
    assert!(s.quit_pressed());
    let mut s = select_with(TC);
    assert_eq!(s.handle(Input::Esc, A), Some(None));
    assert!(!s.quit_pressed());

    let mut c = confirm_with(TC);
    assert_eq!(c.handle(Input::CtrlC, A), Some(None));
    assert!(c.quit_pressed());
    // esc_no: Esc answers No, not a quit
    let mut d = danger_with(TC);
    assert_eq!(d.handle(Input::Esc, A), Some(Some(false)));
    assert!(!d.quit_pressed());
    let mut d = danger_with(TC);
    assert_eq!(d.handle(Input::Char('q'), A), Some(None));
    assert!(d.quit_pressed());

    let mut t = text_with(TC);
    assert!(t.handle(Input::Char('q'), A).is_none(), "q types on text");
    assert!(!t.quit_pressed());
    assert!(t.handle(Input::CtrlC, A).is_some());
    assert!(t.quit_pressed());

    let mut m = multi_with(TC);
    assert_eq!(m.handle(Input::Char('q'), A), Some(None));
    assert!(m.quit_pressed());
    let mut m = multi_with(TC);
    assert_eq!(m.handle(Input::Esc, A), Some(None));
    assert!(!m.quit_pressed());
}

// ---------- long questions ----------

const LONG: &str = "Point package.json scripts at fsr (`npm run dev` → `fsr run dev`)? Teammates will need fsr installed";

fn long_confirm() -> ConfirmScreen {
    ConfirmScreen::new(app(), Confirm::new(LONG).default(false).esc_no())
}

#[test]
fn a_long_question_is_shown_whole_in_its_own_case_and_keeps_the_hint() {
    for (w, h) in [(80, 24), (60, 20), (100, 30)] {
        let mut c = long_confirm();
        let buf = render_buf(&mut c, w, h);
        let ls = lines(&buf);
        let t = ls.join("\n");
        assert!(t.contains("[y / n]"), "{w}x{h} hint:\n{t}");
        // the full original-case text, wrapped over the rows under the title
        let flat: String = ls
            .iter()
            .map(|l| l.trim_matches(|c| c == '│' || c == ' ').to_string())
            .collect::<Vec<_>>()
            .join(" ");
        assert!(
            flat.contains("Teammates will need fsr installed"),
            "{w}x{h}:\n{t}"
        );
        assert!(flat.contains("`npm run dev`"), "{w}x{h}:\n{t}");
        assert!(t.contains("[y] Yes"), "{w}x{h} buttons:\n{t}");
        assert_frame_geometry(&buf);
    }
}

#[test]
fn a_short_question_takes_no_extra_rows() {
    let mut c = confirm_with(TC);
    let t = render_text(&mut c, 80, 24);
    assert_eq!(
        t.matches("Add git tag?").count(),
        0,
        "only the upper-case title:\n{t}"
    );
    assert!(t.contains("ADD GIT TAG? [y / n]"));
}

#[test]
fn the_suffix_survives_a_clipped_title() {
    let mut c = ConfirmScreen::new(
        app(),
        Confirm::new(format!(
            "Publish @scope/{}@10.20.30-beta.4 with tag next?",
            "x".repeat(60)
        ))
        .danger(true),
    );
    let t = render_text(&mut c, 80, 24);
    let title = t.lines().find(|l| l.contains("! PUBLISH")).unwrap();
    assert!(title.contains("…") && title.contains("[y / n]"), "{title}");
    assert!(t.contains("with tag next?"), "{t}");
}

// ---------- label column ----------

#[test]
fn label_column_uses_half_the_list_when_it_is_wide() {
    assert_eq!(
        label_col(25, 78),
        25,
        "80 cols: 'Files in package.json (2)' fits"
    );
    assert_eq!(label_col(25, 98), 25);
    assert_eq!(label_col(25, 40), 24, "narrow lists keep the 24 cap");
    assert_eq!(label_col(60, 78), 39);
    assert_eq!(label_col(7, 200), 7);
}

#[test]
fn files_in_package_json_label_is_not_clipped_at_80_cols() {
    let files = vec!["conf.json".to_string(), "b.json".to_string()];
    let mut s = fsr::ui::prompt::SelectScreen::new(
        app(),
        "Which files?",
        fsr::encryption::target_choices(&files, true),
        0,
    );
    let t = render_text(&mut s, 80, 24);
    assert!(t.contains("Files in package.json (2)"), "{t}");
}

// ---------- text warning ----------

#[test]
fn typing_clears_the_empty_submit_warning() {
    for edit in [Input::Char('f'), Input::Backspace, Input::CtrlU] {
        let mut t = TextScreen::new(app(), Text::new("Name new feature branch"));
        assert!(t.handle(Input::Enter, A).is_none());
        assert_eq!(t.status().text, "Type a value first");
        assert_eq!(t.status().severity, Severity::Warn);
        t.handle(edit.clone(), A);
        assert_eq!(t.status().text, "Type and press Enter.", "{edit:?}");
        assert_eq!(t.status().severity, Severity::Info);
    }
    let mut s = TextScreen::secret(app(), "Secret key", "");
    s.handle(Input::Enter, A);
    s.handle(Input::Char('k'), A);
    assert_eq!(
        s.status().text,
        "Type it and press Enter. It is never shown."
    );
}

#[test]
fn a_long_secret_is_kept_whole() {
    let mut s = TextScreen::secret(app(), "Secret key", "");
    let typed = "ab".repeat(1500);
    for c in typed.chars() {
        s.handle(Input::Char(c), A);
    }
    assert_eq!(s.value(), typed);
}
