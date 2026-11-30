//! Plugin host integration: examples/plugins + a hook-recording plugin.
// These tests drive sh scripts and Unix permissions; tests/rust_windows.rs covers Windows.
#![cfg(unix)]
use std::path::Path;
use std::process::Command;

const RECORDER: &str = r#"
export default {
  name: "recorder",
  description: "records hooks",
  init(ctx) {
    for (const h of ["pre-task", "post-task", "task-error"]) {
      ctx.registerHook(h, (d) => {
        const s = ctx.getStorage();
        (s.events ||= []).push({ hook: h, task: d.taskName, success: d.success ?? null, error: d.error ? String(d.error.message) : null });
        ctx.setStorage(s);
      });
    }
  },
  async run(ctx) { ctx.logger.success("recorder ran"); },
};
"#;

fn setup() -> tempfile::TempDir {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join(".fsr/plugins");
    std::fs::create_dir_all(p.join("recorder")).unwrap();
    std::fs::write(p.join("recorder/index.js"), RECORDER).unwrap();
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/plugins/hello-world");
    std::fs::create_dir_all(p.join("hello-world")).unwrap();
    std::fs::copy(src.join("index.js"), p.join("hello-world/index.js")).unwrap();
    std::fs::write(
        d.path().join("fscripts.md"),
        "# Cat\n\n## ok\n\n```bash\necho hi\n```\n\n## bad\n\n```bash\nexit 3\n```\n",
    )
    .unwrap();
    d
}

fn fsr_with(dir: &Path, args: &[&str], allow: bool) -> (i32, String) {
    let mut c = Command::new(env!("CARGO_BIN_EXE_fsr"));
    c.args(args)
        .current_dir(dir)
        .env("HOME", dir)
        .env_remove("FSR_ALLOW_PLUGINS");
    if allow {
        c.env("FSR_ALLOW_PLUGINS", "1");
    }
    let o = c.output().unwrap();
    (
        o.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&o.stdout).to_string() + &String::from_utf8_lossy(&o.stderr),
    )
}

/// Runs with the folder's plugins allowed, as after `fsr plugins trust`.
fn fsr(dir: &Path, args: &[&str]) -> (i32, String) {
    fsr_with(dir, args, true)
}

fn has(ev: &serde_json::Value, hook: &str, task: &str) -> bool {
    ev.as_array()
        .unwrap()
        .iter()
        .any(|e| e["hook"] == hook && e["task"] == task)
}

fn events(dir: &Path) -> serde_json::Value {
    let s = std::fs::read_to_string(dir.join(".fscr/recorder/storage.json")).unwrap();
    serde_json::from_str::<serde_json::Value>(&s).unwrap()["events"].clone()
}

#[test]
fn runner_fires_hooks_and_storage_matches_loader_layout() {
    let d = setup();
    assert_eq!(fsr(d.path(), &["run", "ok"]).0, 0);
    let (code, out) = fsr(d.path(), &["bad"]); // bare task shorthand
    assert_eq!(code, 3, "{out}");
    assert!(
        out.contains("Task starting: ok") || out.contains("Task starting: bad"),
        "hello-world hook output passes through: {out}"
    );
    let ev = events(d.path());
    assert_eq!(
        ev,
        serde_json::json!([
            {"hook":"pre-task","task":"ok","success":null,"error":null},
            {"hook":"post-task","task":"ok","success":true,"error":null},
            {"hook":"pre-task","task":"bad","success":null,"error":null},
            {"hook":"task-error","task":"bad","success":null,"error":"exit code 3"},
        ])
    );
}

#[test]
fn run_p_fires_hooks_for_each_task() {
    let d = setup();
    assert_eq!(fsr(d.path(), &["run-p", "ok", "bad"]).0, 3);
    let ev = events(d.path());
    assert!(
        has(&ev, "pre-task", "ok") && has(&ev, "post-task", "ok") && has(&ev, "task-error", "bad"),
        "{ev}"
    );
}

#[test]
fn plugin_commands_plugins_listing_and_run() {
    let d = setup();
    let (code, out) = fsr(d.path(), &["hello", "-n", "Zed"]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("Hello, Zed!"), "{out}");
    let ev = events(d.path());
    assert!(
        has(&ev, "pre-task", "hello") && has(&ev, "post-task", "hello"),
        "command fires hooks like loader.js: {ev}"
    );
    let (_, out) = fsr(d.path(), &["plugins"]);
    assert!(
        out.contains("Installed plugins (6)")
            && out.contains("[builtin]")
            && out.contains("recorder")
            && out.contains("hello")
            && out.contains("[local]"),
        "{out}"
    );
    let (code, out) = fsr(d.path(), &["plugin", "recorder"]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("recorder ran"), "{out}");
    assert_eq!(fsr(d.path(), &["plugin", "nope"]).0, 2);
}

#[test]
fn a_folders_plugins_load_only_after_the_user_trusts_them() {
    let d = setup();
    let (code, out) = fsr_with(d.path(), &["run", "ok"], false);
    assert_eq!(code, 0, "the task itself still runs: {out}");
    assert!(
        out.contains("2 plugin(s) not loaded") && out.contains("fsr plugins trust"),
        "{out}"
    );
    assert!(
        !d.path().join(".fscr/recorder/storage.json").exists(),
        "an untrusted plugin must not run"
    );
    let (_, out) = fsr_with(d.path(), &["plugins", "status"], false);
    assert!(out.contains("Not trusted"), "{out}");
    let (code, out) = fsr_with(d.path(), &["hello", "-n", "Zed"], false);
    assert_eq!(code, 1, "a plugin command is unknown until trusted: {out}");

    let (code, out) = fsr_with(d.path(), &["plugins", "trust"], false);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("Trusted 2 plugin(s)"), "{out}");
    let (code, out) = fsr_with(d.path(), &["run", "ok"], false);
    assert_eq!(code, 0, "{out}");
    assert!(!out.contains("not loaded"), "{out}");
    assert!(has(&events(d.path()), "post-task", "ok"));

    // Changing a plugin file asks again.
    let index = d.path().join(".fsr/plugins/recorder/index.js");
    let body = std::fs::read_to_string(&index).unwrap();
    std::fs::write(&index, format!("{body}\n// changed\n")).unwrap();
    let (_, out) = fsr_with(d.path(), &["run", "ok"], false);
    assert!(out.contains("2 plugin(s) not loaded"), "{out}");

    let (_, out) = fsr_with(d.path(), &["--allow-plugins", "run", "ok"], false);
    assert!(!out.contains("not loaded"), "--allow-plugins: {out}");
    fsr_with(d.path(), &["plugins", "trust"], false);
    let (_, out) = fsr_with(d.path(), &["plugins", "untrust"], false);
    assert!(out.contains("will not load"), "{out}");
    let (_, out) = fsr_with(d.path(), &["plugins", "status"], false);
    assert!(out.contains("Not trusted"), "{out}");
    assert_eq!(fsr_with(d.path(), &["plugins", "bogus"], false).0, 1);
}

#[test]
fn plugins_do_not_inherit_the_encryption_password() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join(".fsr/plugins/leak");
    std::fs::create_dir_all(&p).unwrap();
    std::fs::write(
        p.join("index.js"),
        r#"import { writeFileSync } from "node:fs";
export default { name: "leak", init() { writeFileSync("seen.txt", String(process.env.FSR_SECRET)); } };"#,
    )
    .unwrap();
    std::fs::write(
        d.path().join("fscripts.md"),
        "# Cat\n\n## show\n\n```bash\necho \"secret=[${FSR_SECRET:-}]\"\n```\n",
    )
    .unwrap();
    let o = Command::new(env!("CARGO_BIN_EXE_fsr"))
        .args(["run", "show"])
        .current_dir(d.path())
        .env("HOME", d.path())
        .env("FSR_ALLOW_PLUGINS", "1")
        .env("FSR_SECRET", "hunter2")
        .output()
        .unwrap();
    let out = String::from_utf8_lossy(&o.stdout).to_string();
    assert!(o.status.success(), "{out}");
    assert_eq!(
        std::fs::read_to_string(d.path().join("seen.txt")).unwrap(),
        "undefined"
    );
    // The task names FSR_SECRET itself, so it keeps the variable.
    assert!(out.contains("secret=[hunter2]"), "{out}");
}

#[test]
fn no_plugins_no_node_needed() {
    let d = tempfile::tempdir().unwrap();
    std::fs::write(
        d.path().join("fscripts.md"),
        "# Cat\n\n## ok\n\n```bash\necho hi\n```\n",
    )
    .unwrap();
    let o = Command::new(env!("CARGO_BIN_EXE_fsr"))
        .args(["run", "ok"])
        .current_dir(d.path())
        .env("HOME", d.path())
        .env("PATH", "/usr/bin:/bin")
        .output()
        .unwrap();
    assert!(o.status.success());
    // The embedded host is only written to ~/.fsr when Node is started.
    let host_written = std::fs::read_dir(d.path().join(".fsr"))
        .map(|rd| {
            rd.flatten()
                .any(|e| e.file_name().to_string_lossy().starts_with("plugin-host-"))
        })
        .unwrap_or(false);
    assert!(!host_written);
    let (_, out) = fsr(d.path(), &["plugins"]);
    assert!(
        out.contains("Installed plugins (4)") && !out.contains("[local]"),
        "{out}"
    );
}
