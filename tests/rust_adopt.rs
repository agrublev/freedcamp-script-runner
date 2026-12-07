//! fsr init / sync / list --json / run args / mcp through the real binary.
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

fn fsr(dir: &Path, args: &[&str]) -> (i32, String) {
    let o = Command::new(env!("CARGO_BIN_EXE_fsr"))
        .args(args)
        .current_dir(dir)
        .env("HOME", dir)
        .env("CI", "1")
        .stdin(Stdio::null())
        .output()
        .unwrap();
    (
        o.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&o.stdout).to_string() + &String::from_utf8_lossy(&o.stderr),
    )
}

fn project() -> tempfile::TempDir {
    let d = tempfile::tempdir().unwrap();
    std::fs::write(
        d.path().join("package.json"),
        "{\n  \"name\": \"demo\",\n  \"scripts\": {\n    \"hello\": \"echo hello\",\n    \"prepare\": \"echo prep\"\n  }\n}\n",
    )
    .unwrap();
    d
}

#[test]
fn init_then_sync_check_then_run_with_args() {
    let d = project();
    assert_eq!(fsr(d.path(), &["sync", "--check"]).0, 1);
    let (code, out) = fsr(d.path(), &["init", "--yes", "--shims"]);
    assert_eq!(code, 0, "{out}");
    let pkg = std::fs::read_to_string(d.path().join("package.json")).unwrap();
    assert!(pkg.contains("\"hello\": \"fsr run hello\""), "{pkg}");
    assert!(pkg.contains("\"prepare\": \"echo prep\""), "{pkg}");
    assert!(
        pkg.find("hello").unwrap() < pkg.find("prepare").unwrap(),
        "order kept"
    );
    assert_eq!(fsr(d.path(), &["sync", "--check"]).0, 0);
    let (code, out) = fsr(d.path(), &["run", "hello", "--loud", "a b"]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("hello --loud a b"), "{out}");
}

#[test]
fn list_json_has_heading_lines() {
    let d = tempfile::tempdir().unwrap();
    std::fs::write(
        d.path().join("fscripts.md"),
        "# Cat\n\n## a\n\n```bash\necho a\n```\n\n## b\n\nDoes b.\n\n```bash\necho b\n```\n",
    )
    .unwrap();
    let (code, out) = fsr(d.path(), &["list", "--json"]);
    assert_eq!(code, 0, "{out}");
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(v["tasks"][0]["line"], 3);
    assert_eq!(v["tasks"][1]["line"], 9);
    assert_eq!(v["tasks"][1]["description"], "Does b.");
}

#[test]
fn mcp_runs_a_task_over_stdio() {
    let d = tempfile::tempdir().unwrap();
    std::fs::write(
        d.path().join("fscripts.md"),
        "# Cat\n\n## hi\n\n```bash\necho from-mcp\n```\n",
    )
    .unwrap();
    let mut child = Command::new(env!("CARGO_BIN_EXE_fsr"))
        .arg("mcp")
        .current_dir(d.path())
        .env("HOME", d.path())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let msgs = [
        r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}"#,
        r#"{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"run_task","arguments":{"name":"hi"}}}"#,
    ];
    child
        .stdin
        .take()
        .unwrap()
        .write_all(format!("{}\n", msgs.join("\n")).as_bytes())
        .unwrap();
    let out = child.wait_with_output().unwrap();
    let lines: Vec<serde_json::Value> = String::from_utf8_lossy(&out.stdout)
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    assert_eq!(lines.len(), 2, "stdout carries only JSON-RPC");
    let text = lines[1]["result"]["content"][0]["text"].as_str().unwrap();
    assert!(
        text.contains("from-mcp") && !text.contains('\x1b'),
        "{text}"
    );
}
