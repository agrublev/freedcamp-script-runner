//! Back navigation end to end: the real binary in a pseudo-terminal. Esc on
//! a screen opened from the bare `fsr` menu returns to the menu; q / Ctrl+C
//! quit; screens opened from the command line still exit on Esc.
//! Never presses `y` (the real clipboard). Unix only (needs a pty).
#![cfg(unix)]

mod common;
use common::pty::{BYE, ESC, MENU, spawn};

/// Search screens (fsr list) show the search row; the dashboard its groups.
const LIST: &str = "CHOOSE TASK TO RUN";
const START: &str = "GROUPS";

#[test]
fn list_esc_goes_back_to_the_menu_then_q_quits() {
    let mut p = spawn(&[]);
    p.wait_for(MENU, 1);
    p.press(b"l");
    p.wait_for(LIST, 1);
    p.press(ESC);
    p.wait_for(MENU, 2);
    assert_eq!(p.count(BYE), 0, "going back prints nothing");
    p.press(b"q");
    assert_eq!(p.exit_code(), Some(0));
    let out = p.text();
    assert_eq!(out.matches(BYE).count(), 1, "bye only at the real quit");
    assert!(out.rfind(MENU).unwrap() < out.rfind(BYE).unwrap());
    assert!(!out.contains("Cancelled"));
}

#[test]
fn start_esc_goes_back_then_esc_on_the_menu_quits() {
    let mut p = spawn(&[]);
    p.wait_for(MENU, 1);
    p.press(b"s");
    p.wait_for(START, 1);
    p.press(ESC);
    p.wait_for(MENU, 2);
    p.press(ESC);
    assert_eq!(p.exit_code(), Some(0));
    assert_eq!(p.count(BYE), 1);
}

#[test]
fn ctrl_c_on_a_screen_from_the_menu_quits_at_once() {
    let mut p = spawn(&[]);
    p.wait_for(MENU, 1);
    p.press(b"l");
    p.wait_for(LIST, 1);
    p.press(b"\x03");
    assert_eq!(p.exit_code(), Some(0));
    let out = p.text();
    assert!(
        out.rfind(LIST).unwrap() > out.rfind(MENU).unwrap(),
        "no menu again"
    );
    assert_eq!(out.matches(BYE).count(), 1);
}

#[test]
fn list_from_the_command_line_exits_on_esc() {
    let mut p = spawn(&["list"]);
    p.wait_for(LIST, 1);
    p.press(ESC);
    assert_eq!(p.exit_code(), Some(0));
    assert_eq!(p.count(MENU), 0, "no menu");
    assert_eq!(p.count(BYE), 1);
}

#[test]
fn back_twice_then_choosing_a_task_still_runs_it() {
    let mut p = spawn(&[]);
    p.wait_for(MENU, 1);
    p.press(b"l");
    p.wait_for(LIST, 1);
    p.press(ESC);
    p.wait_for(MENU, 2);
    p.press(b"s");
    p.wait_for(START, 1);
    p.press(ESC);
    p.wait_for(MENU, 3);
    p.press(b"l");
    p.wait_for(LIST, 2);
    p.press(b"hello");
    p.press(b"\r");
    assert_eq!(p.exit_code(), Some(0));
    let out = p.text();
    assert!(out.contains("HELLO_RAN"), "{out}");
    assert_eq!(out.matches(BYE).count(), 0);
}

#[test]
fn esc_on_the_first_prompt_of_a_menu_command_goes_back() {
    // `bump` asks "How big of a bump is this?" first (a framed select
    // screen whose bar says `[Esc] Back`).
    let mut p = spawn(&[]);
    p.wait_for(MENU, 1);
    p.press(b"b");
    p.wait_for("HOW BIG OF A BUMP IS THIS?", 1);
    assert!(p.text().contains("1.0.0 → 1.0.1"), "version preview");
    p.press(ESC);
    p.wait_for(MENU, 2);
    p.press(b"q");
    assert_eq!(p.exit_code(), Some(0));
    assert_eq!(p.count(BYE), 1);
}

/// The signal handlers only set a flag: a picker must notice it and exit
/// (it used to ignore SIGTERM and spin after SIGHUP).
#[test]
fn sigterm_ends_a_screen_opened_from_the_command_line() {
    let mut p = spawn(&["list"]);
    p.wait_for(LIST, 1);
    p.signal(nix::sys::signal::Signal::SIGTERM);
    assert_eq!(p.exit_code(), Some(128 + 15));
    let out = p.text();
    assert_eq!(out.matches(BYE).count(), 0, "no goodbye on a signal");
    assert!(
        out.rfind("\x1b[?25h") > out.rfind("\x1b[?25l"),
        "cursor restored"
    );
}

#[test]
fn sigterm_ends_the_menu_after_a_back_navigation() {
    let mut p = spawn(&[]);
    p.wait_for(MENU, 1);
    p.press(b"l");
    p.wait_for(LIST, 1);
    p.press(ESC);
    p.wait_for(MENU, 2);
    p.signal(nix::sys::signal::Signal::SIGTERM);
    assert_eq!(p.exit_code(), Some(128 + 15));
    assert_eq!(p.count(BYE), 0);
}

#[test]
fn sighup_ends_a_screen_instead_of_spinning() {
    let mut p = spawn(&["start"]);
    p.wait_for(START, 1);
    p.signal(nix::sys::signal::Signal::SIGHUP);
    assert_eq!(p.exit_code(), Some(128 + 1));
}
