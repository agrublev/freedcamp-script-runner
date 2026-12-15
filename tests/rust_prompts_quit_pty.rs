//! `q` / Ctrl+C / a signal on a question stop the whole command (the real
//! binary in a pseudo-terminal, temp project, temp `HOME`, fake key).
//! Esc keeps its per-screen meaning (No, Skip, Cancel, Back). Unix only.
//! Never presses `y` on a dashboard or list screen (real clipboard).
#![cfg(unix)]

mod common;
use common::pty::{ENTER, ESC, MENU, Pty, project, spawn_in};
use std::process::Command;

/// Obviously fake; never a real key.
const FAKE_KEY: &str = "FAKE-KEY-FOR-TESTS-123";
const OVERWRITE_A: &str = "OVERWRITE .A.JSON?";

/// Two configured files; `.a.json` already exists, so the first file asks
/// before it is overwritten.
fn two_files() -> tempfile::TempDir {
    let d = tempfile::tempdir().unwrap();
    let w = |n: &str, s: &str| std::fs::write(d.path().join(n), s).unwrap();
    w(
        "package.json",
        r#"{"name":"demo","version":"1.0.0","fscripts":{"encryptedFiles":["a.json","b.json"]}}"#,
    );
    w("a.json", r#"{"a":1}"#);
    w("b.json", r#"{"b":2}"#);
    w(".a.json", "OLD");
    d
}

fn encrypt_two_files() -> Pty {
    let p = spawn_in(
        two_files(),
        &["encryption", "encrypt"],
        &[("FSR_SECRET", FAKE_KEY)],
    );
    p.wait_for("WHICH FILES?", 1);
    p
}

fn assert_nothing_more_written(p: &Pty) {
    assert!(
        !p.path().join(".b.json").exists(),
        "b.json was encrypted:\n{}",
        p.text()
    );
    assert!(
        !p.path().join(".gitignore").exists(),
        ".gitignore was written"
    );
    assert_eq!(
        std::fs::read_to_string(p.path().join(".a.json")).unwrap(),
        "OLD"
    );
}

#[test]
fn ctrl_c_on_an_overwrite_question_stops_before_the_next_file() {
    for key in [b"\x03".as_slice(), b"q"] {
        let mut p = encrypt_two_files();
        p.press(ENTER);
        p.wait_for(OVERWRITE_A, 1);
        p.press(key);
        assert_eq!(p.exit_code(), Some(1), "{key:?}");
        assert_nothing_more_written(&p);
        assert!(p.text().contains("Cancelled."));
    }
}

#[test]
fn sigterm_on_an_overwrite_question_stops_before_the_next_file() {
    let mut p = encrypt_two_files();
    p.press(ENTER);
    p.wait_for(OVERWRITE_A, 1);
    p.signal(nix::sys::signal::Signal::SIGTERM);
    assert_eq!(p.exit_code(), Some(143));
    assert_nothing_more_written(&p);
}

#[test]
fn esc_on_an_overwrite_question_answers_no_and_goes_on() {
    let mut p = encrypt_two_files();
    p.press(ENTER);
    p.wait_for(OVERWRITE_A, 1);
    p.press(ESC);
    assert_eq!(p.exit_code(), Some(0));
    assert!(p.path().join(".b.json").exists());
    assert!(p.path().join(".gitignore").exists());
    assert_eq!(
        std::fs::read_to_string(p.path().join(".a.json")).unwrap(),
        "OLD"
    );
}

#[test]
fn ctrl_c_on_a_command_line_prompt_exits_1() {
    // the secret screen of `fsr encrypt <file>` (no FSR_SECRET)
    let d = two_files();
    let mut p = spawn_in(d, &["encrypt", "b.json"], &[]);
    p.wait_for("SECRET KEY", 1);
    p.press(b"\x03");
    assert_eq!(p.exit_code(), Some(1));
    assert!(!p.path().join("b.json.encrypted").exists());
    // the danger confirm of `fsr generate`
    let mut p = spawn_in(project(), &["generate"], &[]);
    p.wait_for("OVERWRITE FSCRIPTS.MD?", 1);
    p.press(b"\x03");
    assert_eq!(p.exit_code(), Some(1));
}

fn init_project() -> tempfile::TempDir {
    let d = tempfile::tempdir().unwrap();
    std::fs::write(
        d.path().join("package.json"),
        r#"{"name":"demo","version":"1.0.0","scripts":{"build":"echo b","test":"echo t","lint":"echo l"}}"#,
    )
    .unwrap();
    std::fs::write(d.path().join("README.md"), "# demo\n").unwrap();
    d
}

#[test]
fn ctrl_c_on_the_first_init_question_stops_fsr_init() {
    let mut p = spawn_in(init_project(), &["init"], &[]);
    p.wait_for("POINT PACKAGE.JSON SCRIPTS", 1);
    p.press(b"\x03");
    assert_eq!(p.exit_code(), Some(1));
    assert!(
        !p.text().contains("BADGE"),
        "the next question opened:\n{}",
        p.text()
    );
    let readme = std::fs::read_to_string(p.path().join("README.md")).unwrap();
    assert_eq!(readme, "# demo\n");
}

#[test]
fn q_on_the_nudge_quits_fsr_instead_of_opening_the_menu() {
    for key in [b"q".as_slice(), b"\x03"] {
        let mut p = spawn_in(init_project(), &[], &[("FSR_NO_NUDGE", "0"), ("CI", "0")]);
        p.wait_for("TURN PACKAGE.JSON SCRIPTS INTO FSCRIPTS.MD?", 1);
        p.press(key);
        assert_eq!(p.exit_code(), Some(1), "{key:?}");
        assert_eq!(p.count(MENU), 0, "menu opened:\n{}", p.text());
        assert!(!p.path().join("fscripts.md").exists());
    }
}

#[test]
fn esc_on_the_nudge_still_opens_the_menu() {
    let mut p = spawn_in(init_project(), &[], &[("FSR_NO_NUDGE", "0"), ("CI", "0")]);
    p.wait_for("TURN PACKAGE.JSON SCRIPTS INTO FSCRIPTS.MD?", 1);
    p.press(ESC);
    p.wait_for(MENU, 1);
    p.press(b"q");
    assert_eq!(p.exit_code(), Some(0));
}

#[test]
fn a_select_answer_prints_its_receipt() {
    let mut p = spawn_in(
        two_files(),
        &["encryption", "encrypt"],
        &[("NO_COLOR", "1")],
    );
    p.wait_for("WHICH FILES?", 1);
    p.press(ENTER);
    p.wait_for("SECRET KEY", 1);
    p.press(ESC); // cancelled from the command line: exits 0, nothing written
    assert_eq!(p.exit_code(), Some(0));
    let out = p.text();
    assert!(
        out.contains("✓ Which files? · Files in package.json (2)"),
        "{out}"
    );
    assert!(!p.path().join(".b.json").exists());
}

#[test]
fn greet_without_a_terminal_names_the_flag() {
    let d = tempfile::tempdir().unwrap();
    let o = Command::new(env!("CARGO_BIN_EXE_fsr"))
        .arg("greet")
        .current_dir(d.path())
        .env("HOME", d.path())
        .env("SHELL", "/bin/zsh")
        .env("FSR_NO_NUDGE", "1")
        .stdin(std::process::Stdio::null())
        .output()
        .unwrap();
    assert_eq!(o.status.code(), Some(1));
    let err = String::from_utf8_lossy(&o.stderr);
    assert!(
        err.contains("--yes") && err.contains("fsr greet install --shell"),
        "{err}"
    );
}
