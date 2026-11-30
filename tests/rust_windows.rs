//! Windows: tasks in `cmd` and `pwsh` blocks, arguments, and the commands a
//! new user meets first. The Unix-only suites (`rust_tasks`, `rust_runner`…)
//! cover the shell behaviour.
#![cfg(windows)]
use std::path::Path;
use std::process::Command;

const MD: &str = "# Tasks\n\n## hello\n\nSays hello.\n\n```cmd\n@echo hello %1\n```\n\n## ps\n\nargs: who=world\n\n```pwsh\nWrite-Output \"ps $env:who $($args -join ',')\"\n```\n\n## fail\n\n```cmd\n@exit /b 3\n```\n\n## data\n\n```json\n{}\n```\n";

fn fsr(dir: &Path, args: &[&str]) -> (i32, String) {
    let o = Command::new(env!("CARGO_BIN_EXE_fsr"))
        .args(args)
        .current_dir(dir)
        .env("HOME", dir)
        .env("USERPROFILE", dir)
        .output()
        .unwrap();
    (
        o.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&o.stdout).to_string() + &String::from_utf8_lossy(&o.stderr),
    )
}

fn setup() -> tempfile::TempDir {
    let d = tempfile::tempdir().unwrap();
    std::fs::write(d.path().join("fscripts.md"), MD).unwrap();
    d
}

#[test]
fn cmd_blocks_run_and_take_arguments() {
    let d = setup();
    let (code, out) = fsr(d.path(), &["run", "hello", "there"]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("hello there"), "{out}");
    let (code, out) = fsr(d.path(), &["run", "fail"]);
    assert_eq!(code, 3, "{out}");
    assert!(out.contains("failed with exit code 3"), "{out}");
}

#[test]
fn pwsh_blocks_get_named_and_extra_arguments() {
    let d = setup();
    let (code, out) = fsr(d.path(), &["run", "ps", "Ada", "x", "y"]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("ps Ada x,y"), "{out}");
}

#[test]
fn list_dry_run_and_unsupported_blocks() {
    let d = setup();
    let (code, out) = fsr(d.path(), &["list", "--plain"]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("hello  Says hello."), "{out}");
    let (code, out) = fsr(d.path(), &["run", "hello", "--dry-run"]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("runs with: cmd /C"), "{out}");
    let (code, out) = fsr(d.path(), &["run", "data"]);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("fsr can't run"), "{out}");
    let (code, out) = fsr(d.path(), &["run", "helo"]);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("Did you mean: hello"), "{out}");
}

#[test]
fn init_and_doctor_work_in_an_empty_folder() {
    let d = tempfile::tempdir().unwrap();
    let (code, out) = fsr(d.path(), &["init"]);
    assert_eq!(code, 0, "{out}");
    assert!(d.path().join("fscripts.md").exists());
    let (code, out) = fsr(d.path(), &["doctor", "--json"]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("\"fscriptsFile\""), "{out}");
}
