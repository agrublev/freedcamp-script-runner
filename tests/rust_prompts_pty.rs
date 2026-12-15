//! The question screens end to end: the real binary in a pseudo-terminal
//! (temp project, temp `HOME`, no `FSR_SECRET`). Unix only.
//! Never presses `y` on a dashboard or list screen (real clipboard); on a
//! prompt screen `y` is safe (no clipboard).
#![cfg(unix)]

mod common;
use common::pty::{BYE, CURSOR_HIDE, CURSOR_SHOW, ENTER, ESC, MENU, project, spawn, spawn_in};
use std::process::Command;

const DIRECTION: &str = "WHICH DIRECTION?";
const OVERWRITE: &str = "OVERWRITE FSCRIPTS.MD?";
const SECRET: &str = "SECRET KEY";
/// Obviously fake; never a real key.
const FAKE_KEY: &str = "FAKE-KEY-FOR-TESTS-123";

fn encryption_project() -> tempfile::TempDir {
    let d = tempfile::tempdir().unwrap();
    std::fs::write(
        d.path().join("package.json"),
        r#"{"name":"demo","version":"1.0.0","fscripts":{"encryptedFiles":["conf.json"]}}"#,
    )
    .unwrap();
    std::fs::write(
        d.path().join("conf.json"),
        r#"{"token":"PLAIN_TOKEN_VALUE"}"#,
    )
    .unwrap();
    d
}

fn git(dir: &std::path::Path, args: &[&str]) {
    let ok = Command::new("git")
        .args(["-c", "user.name=t", "-c", "user.email=t@example.com"])
        .args(args)
        .current_dir(dir)
        .env("HOME", dir)
        .status()
        .unwrap()
        .success();
    assert!(ok, "git {args:?} failed");
}

#[test]
fn menu_e_shows_the_direction_screen_and_esc_returns_to_the_menu() {
    let mut p = spawn(&[]);
    p.wait_for(MENU, 1);
    p.press(b"e");
    p.wait_for(DIRECTION, 1);
    p.press(ESC);
    p.wait_for(MENU, 2);
    assert_eq!(p.count(BYE), 0, "going back prints nothing");
    p.press(b"q");
    assert_eq!(p.exit_code(), Some(0));
    assert_eq!(p.count(BYE), 1);
    assert!(!p.text().contains("Cancelled"));
}

#[test]
fn menu_e_then_e_opens_the_file_picker() {
    let mut p = spawn(&[]);
    p.wait_for(MENU, 1);
    p.press(b"e");
    p.wait_for(DIRECTION, 1);
    p.press(b"e");
    p.wait_for("CHOOSE A FILE", 1);
    p.press(b"\x03");
    assert_eq!(p.exit_code(), Some(0));
    assert!(!p.text().contains(SECRET), "no secret screen before a file");
}

#[test]
fn q_on_a_select_screen_from_the_menu_quits_without_going_back() {
    let mut p = spawn(&[]);
    p.wait_for(MENU, 1);
    p.press(b"e");
    p.wait_for(DIRECTION, 1);
    p.press(b"q");
    assert_eq!(p.exit_code(), Some(0));
    let out = p.text();
    assert_eq!(out.matches(MENU).count(), 1, "no menu again");
    assert!(out.contains("Cancelled."), "q stops the command:\n{out}");
}

#[test]
fn encrypt_asks_the_key_on_the_secret_screen_and_never_leaks_it() {
    let mut p = spawn_in(encryption_project(), &["encryption", "encrypt"], &[]);
    p.wait_for("WHICH FILES?", 1);
    p.press(ENTER); // Files in package.json
    p.wait_for(SECRET, 1);
    p.press(FAKE_KEY.as_bytes());
    p.press(ENTER);
    assert_eq!(p.exit_code(), Some(0));
    let out = p.text();
    assert!(!out.contains(FAKE_KEY), "key leaked:\n{out}");
    assert!(
        out.contains("Secret key") && out.contains("(hidden)"),
        "{out}"
    );
    assert!(out.contains("ENCRYPTED FILE:"), "{out}");
    let enc = p.path().join(".conf.json");
    assert!(enc.exists(), "encrypted file written");
    let bytes = std::fs::read(&enc).unwrap();
    assert!(!String::from_utf8_lossy(&bytes).contains("PLAIN_TOKEN_VALUE"));
    // Decrypts with that key (set only for this command).
    let st = Command::new(env!("CARGO_BIN_EXE_fsr"))
        .args(["decrypt", ".conf.json", "-o", "out.json", "--yes"])
        .current_dir(p.path())
        .env("HOME", p.path())
        .env("FSR_SECRET", FAKE_KEY)
        .env("FSR_NO_NUDGE", "1")
        .output()
        .unwrap();
    assert!(
        st.status.success(),
        "{}",
        String::from_utf8_lossy(&st.stderr)
    );
    let plain = std::fs::read_to_string(p.path().join("out.json")).unwrap();
    assert!(plain.contains("PLAIN_TOKEN_VALUE"));
}

fn generate_project() -> (tempfile::TempDir, String) {
    let d = project();
    let before = std::fs::read_to_string(d.path().join("fscripts.md")).unwrap();
    (d, before)
}

#[test]
fn generate_danger_confirm_n_keeps_the_file() {
    let (d, before) = generate_project();
    let mut p = spawn_in(d, &["generate"], &[]);
    p.wait_for(OVERWRITE, 1);
    p.press(b"n");
    assert_eq!(p.exit_code(), Some(0));
    let out = p.text();
    assert!(
        out.contains("Overwrite fscripts.md?") && out.contains("No"),
        "{out}"
    );
    assert!(out.contains("Generation cancelled."), "{out}");
    assert_eq!(
        std::fs::read_to_string(p.path().join("fscripts.md")).unwrap(),
        before
    );
}

#[test]
fn generate_danger_confirm_y_rewrites_the_file() {
    let (d, before) = generate_project();
    let mut p = spawn_in(d, &["generate"], &[]);
    p.wait_for(OVERWRITE, 1);
    p.press(b"y");
    assert_eq!(p.exit_code(), Some(0));
    let now = std::fs::read_to_string(p.path().join("fscripts.md")).unwrap();
    assert_ne!(now, before);
    assert!(now.contains("## hello") && now.contains("echo hi"), "{now}");
    assert!(p.text().contains("generated successfully"));
}

#[test]
fn generate_danger_confirm_defaults_to_no_on_enter() {
    let (d, before) = generate_project();
    let mut p = spawn_in(d, &["generate"], &[]);
    p.wait_for(OVERWRITE, 1);
    p.press(ENTER);
    assert_eq!(p.exit_code(), Some(0));
    assert_eq!(
        std::fs::read_to_string(p.path().join("fscripts.md")).unwrap(),
        before
    );
}

#[test]
fn sigterm_on_a_prompt_screen_exits_143_and_restores_the_cursor() {
    let mut p = spawn(&["encryption"]);
    p.wait_for(DIRECTION, 1);
    p.signal(nix::sys::signal::Signal::SIGTERM);
    assert_eq!(p.exit_code(), Some(128 + 15));
    let out = p.text();
    assert_eq!(out.matches(BYE).count(), 0, "no goodbye on a signal");
    assert!(
        out.rfind(CURSOR_SHOW) > out.rfind(CURSOR_HIDE),
        "cursor restored"
    );
}

fn branch_project() -> tempfile::TempDir {
    let d = project();
    git(d.path(), &["init", "-q", "-b", "Development"]);
    git(d.path(), &["add", "."]);
    git(d.path(), &["commit", "-q", "-m", "init"]);
    d
}

fn branches(dir: &std::path::Path) -> String {
    let o = Command::new("git")
        .args(["branch", "--format=%(refname:short)"])
        .current_dir(dir)
        .output()
        .unwrap();
    String::from_utf8_lossy(&o.stdout).into_owned()
}

#[test]
fn branch_text_screen_esc_creates_no_branch() {
    let mut p = spawn_in(branch_project(), &["branch"], &[]);
    p.wait_for("NAME NEW FEATURE BRANCH", 1);
    p.press(ESC);
    assert_eq!(p.exit_code(), Some(0));
    assert!(p.text().contains("Cancelled — no branch created."));
    assert_eq!(branches(p.path()).trim(), "Development");
}

#[test]
fn branch_text_screen_types_q_and_creates_the_branch() {
    let mut p = spawn_in(branch_project(), &["branch"], &[]);
    p.wait_for("NAME NEW FEATURE BRANCH", 1);
    p.press(b"feat/q-test");
    p.press(ENTER);
    assert_eq!(p.exit_code(), Some(0));
    let out = p.text();
    assert!(out.contains("Name new feature branch"), "receipt:\n{out}");
    assert!(branches(p.path()).contains("feat/q-test"));
}

#[test]
fn cancel_prints_no_receipt() {
    let mut p = spawn_in(encryption_project(), &["encryption", "encrypt"], &[]);
    p.wait_for("WHICH FILES?", 1);
    p.press(ESC); // cancelled from the command line: no receipt
    assert_eq!(p.exit_code(), Some(0));
    let out = p.text();
    assert!(out.contains("Cancelled."), "{out}");
    assert!(!out.contains('✓'), "no receipt for a cancel:\n{out}");
}

#[test]
fn bare_prompt_command_without_a_terminal_fails_with_a_hint() {
    let d = encryption_project();
    let o = Command::new(env!("CARGO_BIN_EXE_fsr"))
        .args(["encryption"])
        .current_dir(d.path())
        .env("HOME", d.path())
        .env("FSR_NO_NUDGE", "1")
        .env_remove("FSR_SECRET")
        .stdin(std::process::Stdio::null())
        .output()
        .unwrap();
    assert!(!o.status.success());
    let err = String::from_utf8_lossy(&o.stderr);
    assert!(err.contains("encrypt or decrypt"), "{err}");
}
