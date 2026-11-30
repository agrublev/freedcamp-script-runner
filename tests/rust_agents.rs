//! `fsr agents`: install / status / summary / uninstall through the binary.
use serde_json::{Value, json};
use std::path::Path;
use std::process::Command;

const FSCRIPTS: &str = "# Build\n\nCompile it.\n\n## build\n\n```bash\necho build\n```\n\n## start\n\n```bash\necho start\n```\n\n# Release\n\n## release\n\n```bash\necho release\n```\n";
const FILES: &[&str] = &[
    "fscripts.md",
    "AGENTS.md",
    "CLAUDE.md",
    "GEMINI.md",
    ".claude/settings.json",
];

/// (exit code, stdout, stderr) of fsr run in `dir` with HOME = `home`. Never
/// the developer's real Claude config: CLAUDE_CONFIG_DIR is cleared.
fn fsr_env(dir: &Path, home: &Path, args: &[&str], env: &[(&str, &Path)]) -> (i32, String, String) {
    let mut c = Command::new(env!("CARGO_BIN_EXE_fsr"));
    c.args(args)
        .current_dir(dir)
        .env("HOME", home)
        .env_remove("CLAUDE_CONFIG_DIR");
    for (k, v) in env {
        c.env(k, v);
    }
    let o = c.output().unwrap();
    (
        o.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&o.stdout).to_string(),
        String::from_utf8_lossy(&o.stderr).to_string(),
    )
}

fn fsr(dir: &Path, args: &[&str]) -> (i32, String, String) {
    fsr_env(dir, dir, args, &[])
}

fn has_git() -> bool {
    Command::new("git").arg("--version").output().is_ok()
}

/// A project with FSCRIPTS, inside a git repo on `Development` when git exists.
fn project() -> tempfile::TempDir {
    let d = tempfile::tempdir().unwrap();
    std::fs::write(d.path().join("fscripts.md"), FSCRIPTS).unwrap();
    if has_git() {
        let ok = Command::new("git")
            .args(["init", "-q", "-b", "Development"])
            .current_dir(d.path())
            .status()
            .unwrap()
            .success();
        assert!(ok);
    }
    d
}

fn read(dir: &Path, f: &str) -> Option<String> {
    std::fs::read_to_string(dir.join(f)).ok()
}

fn snapshot(dir: &Path) -> Vec<Option<String>> {
    FILES.iter().map(|f| read(dir, f)).collect()
}

#[test]
fn install_wires_the_agents_and_is_idempotent() {
    let d = project();
    let p = d.path();
    let (code, out, err) = fsr(p, &["agents", "install"]);
    assert_eq!(code, 0, "{out}{err}");
    for f in [
        "fscripts.md",
        "AGENTS.md",
        "CLAUDE.md",
        ".claude/settings.json",
    ] {
        assert!(out.contains(f), "{out}");
    }

    let f = read(p, "fscripts.md").unwrap();
    assert!(f.starts_with("# Agent Guide\n"), "{f}");
    assert!(f.ends_with(FSCRIPTS), "the tasks stay as they were");
    for line in [
        "- start the app: `fsr run start`",
        "- build: `fsr run build`",
        "- release: `fsr run release`",
    ] {
        assert!(f.contains(line), "{f}");
    }
    if has_git() {
        assert!(f.contains("Never commit directly to `Development`."), "{f}");
    }

    let a = read(p, "AGENTS.md").unwrap();
    assert!(
        a.starts_with("# Agent instructions\n\n<!-- fsr:agents:start"),
        "{a}"
    );
    assert!(a.contains("Run tasks with `fsr run <name>`"), "{a}");
    let c = read(p, "CLAUDE.md").unwrap();
    assert!(
        c.contains("\n@AGENTS.md\n@fscripts.md\n<!-- fsr:agents:end -->"),
        "{c}"
    );
    assert!(read(p, "GEMINI.md").is_none());

    let s: Value = serde_json::from_str(&read(p, ".claude/settings.json").unwrap()).unwrap();
    let group = &s["hooks"]["SessionStart"][0];
    assert_eq!(group["matcher"], "startup|clear");
    assert_eq!(group["hooks"][0]["command"], "fsr --agents-hook; exit 0");
    let missing = Command::new("sh")
        .args(["-c", "fsr-not-installed --agents-hook; exit 0"])
        .output()
        .unwrap();
    assert!(missing.status.success() && missing.stdout.is_empty());
    #[cfg(unix)]
    for f in ["AGENTS.md", "CLAUDE.md", ".claude/settings.json"] {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(p.join(f)).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o644, "{f} is readable by the team");
    }

    let before = snapshot(p);
    let (code, out, _) = fsr(p, &["agents", "install"]);
    assert_eq!(code, 0);
    assert_eq!(snapshot(p), before, "second install changes nothing");
    assert_eq!(out.matches("unchanged").count(), 4, "{out}");

    let (_, list, _) = fsr(p, &["list", "--plain"]);
    assert!(list.contains("build") && list.contains("release"), "{list}");
    assert!(
        !list.contains("Agent Guide") && !list.contains("Commits"),
        "{list}"
    );
}

#[test]
fn summary_text_and_hook_json() {
    let d = project();
    let p = d.path();
    fsr(p, &["agents", "install"]);
    let (code, text, _) = fsr(p, &["agents", "summary"]);
    assert_eq!(code, 0);
    assert!(
        text.starts_with("fscripts.md · 3 tasks · run one with `fsr run <task>`\n"),
        "{text}"
    );
    assert!(text.contains("  Build    build · start\n"), "{text}");
    assert!(
        text.contains("\nAgent Guide\n") && text.contains("  Commits "),
        "{text}"
    );

    let (code, raw, err) = fsr(p, &["agents", "summary", "--hook"]);
    assert_eq!((code, err.as_str()), (0, ""));
    assert_eq!(raw.lines().count(), 1, "one JSON object: {raw}");
    let v: Value = serde_json::from_str(&raw).unwrap();
    assert_eq!(v["systemMessage"].as_str().unwrap(), text.trim_end());
    assert_eq!(v["hookSpecificOutput"]["hookEventName"], "SessionStart");
    assert_eq!(
        fsr(p, &["--agents-hook"]),
        (0, raw.clone(), String::new()),
        "the hook entry point prints the same JSON"
    );

    let empty = tempfile::tempdir().unwrap();
    assert_eq!(
        fsr(empty.path(), &["agents", "summary", "--hook"]),
        (0, String::new(), String::new())
    );
    let (code, _, err) = fsr(empty.path(), &["agents", "summary"]);
    assert_eq!(code, 1);
    assert!(err.contains("No fscripts.md"), "{err}");
}

#[test]
fn status_is_a_dry_run_of_install() {
    let d = project();
    let p = d.path();
    let before = snapshot(p);
    let (code, out, _) = fsr(p, &["agents", "status"]);
    assert_eq!(code, 0);
    assert!(
        out.contains("✗ fscripts.md") && out.contains("no # Agent Guide section"),
        "{out}"
    );
    assert!(
        out.contains("missing") && out.contains("fsr agents install"),
        "{out}"
    );
    assert_eq!(snapshot(p), before, "status writes nothing");
    let (_, bare, _) = fsr(p, &["agents"]);
    assert_eq!(bare, out, "bare `fsr agents` off a terminal = status");
    fsr(p, &["agents", "install"]);
    let (_, out, _) = fsr(p, &["agents", "status"]);
    assert!(out.contains("Ready") && !out.contains('✗'), "{out}");
    let none = tempfile::tempdir().unwrap();
    let (code, out, _) = fsr(none.path(), &["agents", "status"]);
    assert_eq!(code, 0);
    assert!(out.contains("fsr generate"), "{out}");
}

#[test]
fn uninstall_removes_only_what_fsr_wrote() {
    let d = project();
    let p = d.path();
    let agents = "# Team rules\n\nBe nice.\n";
    let claude = "# Claude\n\nUse tabs.\n";
    std::fs::write(p.join("AGENTS.md"), agents).unwrap();
    std::fs::write(p.join("CLAUDE.md"), claude).unwrap();
    std::fs::create_dir_all(p.join(".claude")).unwrap();
    std::fs::write(
        p.join(".claude/settings.json"),
        r#"{"permissions": {"allow": ["Bash(ls)"]}}"#,
    )
    .unwrap();
    assert_eq!(fsr(p, &["agents", "install"]).0, 0);
    assert!(
        read(p, "AGENTS.md")
            .unwrap()
            .starts_with(&format!("{agents}\n<!-- fsr:agents:start"))
    );
    assert!(
        read(p, "CLAUDE.md")
            .unwrap()
            .starts_with(&format!("{claude}\n<!-- fsr:agents:start"))
    );

    let (code, out, _) = fsr(p, &["agents", "uninstall"]);
    assert_eq!(code, 0, "{out}");
    assert_eq!(read(p, "AGENTS.md").unwrap(), agents);
    assert_eq!(read(p, "CLAUDE.md").unwrap(), claude);
    let s: Value = serde_json::from_str(&read(p, ".claude/settings.json").unwrap()).unwrap();
    assert_eq!(s, json!({"permissions": {"allow": ["Bash(ls)"]}}));
    assert!(
        read(p, "fscripts.md").unwrap().starts_with("# Agent Guide"),
        "guide kept"
    );

    let fresh = project();
    let f = fresh.path();
    fsr(f, &["agents", "install"]);
    fsr(f, &["agents", "uninstall"]);
    for gone in ["AGENTS.md", "CLAUDE.md", ".claude/settings.json"] {
        assert!(read(f, gone).is_none(), "{gone} should be deleted");
    }
    assert!(!f.join(".claude").exists(), "the emptied .claude/ goes too");
    let (_, out, _) = fsr(f, &["agents", "uninstall"]);
    assert!(out.contains("Nothing to remove"), "{out}");
}

#[test]
fn flags_and_files_the_user_already_set_up() {
    let d = project();
    let p = d.path();
    std::fs::write(p.join("CLAUDE.md"), "@AGENTS.md\n@fscripts.md\n").unwrap();
    let (code, out, _) = fsr(p, &["agents", "install", "--gemini", "--no-hook"]);
    assert_eq!(code, 0, "{out}");
    assert_eq!(read(p, "CLAUDE.md").unwrap(), "@AGENTS.md\n@fscripts.md\n");
    let g = read(p, "GEMINI.md").unwrap();
    assert!(g.contains("\n@./AGENTS.md\n@./fscripts.md\n"), "{g}");
    assert!(read(p, ".claude/settings.json").is_none());

    let guide = "# Agent Guide\n\n## Commits\n\nUse gitmoji.\n\n";
    let custom = tempfile::tempdir().unwrap();
    let c = custom.path();
    std::fs::write(c.join("fscripts.md"), format!("{guide}{FSCRIPTS}")).unwrap();
    fsr(c, &["agents", "install"]);
    assert_eq!(
        read(c, "fscripts.md").unwrap(),
        format!("{guide}{FSCRIPTS}")
    );
    let (_, text, _) = fsr(c, &["agents", "summary"]);
    assert!(
        text.ends_with("Agent Guide\n  Commits  Use gitmoji.\n"),
        "{text}"
    );
}

#[test]
fn broken_settings_json_aborts_before_writing() {
    let d = project();
    let p = d.path();
    std::fs::create_dir_all(p.join(".claude")).unwrap();
    std::fs::write(p.join(".claude/settings.json"), "{oops").unwrap();
    let before = snapshot(p);
    let (code, _, err) = fsr(p, &["agents", "install"]);
    assert_eq!(code, 1);
    assert!(err.contains("parsing .claude/settings.json"), "{err}");
    assert_eq!(snapshot(p), before);
    assert_eq!(fsr(p, &["agents", "install", "--no-hook"]).0, 0);
    let (code, _, err) = fsr(p, &["agents", "nope"]);
    assert_eq!(code, 1);
    assert!(err.contains("Invalid action 'nope'"), "{err}");
}

#[cfg(unix)]
#[test]
fn symlinks_are_never_written_through_or_replaced() {
    use std::os::unix::fs::symlink;
    let d = project();
    let p = d.path();
    std::fs::write(p.join("AGENTS.md"), "# Team rules\n\nBe nice.\n").unwrap();
    symlink("AGENTS.md", p.join("CLAUDE.md")).unwrap();
    let outside = tempfile::tempdir().unwrap();
    std::fs::write(outside.path().join("g.md"), "shared\n").unwrap();
    symlink(outside.path().join("g.md"), p.join("GEMINI.md")).unwrap();

    let (code, out, err) = fsr(p, &["agents", "install", "--no-hook"]);
    assert_eq!(code, 1, "the outside link needs a hand edit: {out}{err}");
    assert!(
        out.contains("! GEMINI.md") && out.contains("symlink: left alone"),
        "{out}"
    );
    for link in ["CLAUDE.md", "GEMINI.md"] {
        let meta = std::fs::symlink_metadata(p.join(link)).unwrap();
        assert!(meta.file_type().is_symlink(), "{link} must stay a symlink");
    }
    assert_eq!(
        std::fs::read_to_string(outside.path().join("g.md")).unwrap(),
        "shared\n"
    );
    let agents = read(p, "AGENTS.md").unwrap();
    assert!(agents.contains("<!-- fsr:agents:start"), "{agents}");
    assert_eq!(
        read(p, "CLAUDE.md").unwrap(),
        agents,
        "the link shows the block"
    );
    assert!(out.contains("symlink to AGENTS.md"), "{out}");
    let (_, status, _) = fsr(p, &["agents", "status", "--no-hook"]);
    assert!(status.contains("✓ CLAUDE.md") && status.contains("symlink to AGENTS.md"));
    assert!(
        status.contains("✗ GEMINI.md") && !status.contains("Ready"),
        "{status}"
    );

    fsr(p, &["agents", "uninstall"]);
    assert!(
        std::fs::symlink_metadata(p.join("CLAUDE.md"))
            .unwrap()
            .file_type()
            .is_symlink()
    );
    assert_eq!(read(p, "AGENTS.md").unwrap(), "# Team rules\n\nBe nice.\n");
}

#[test]
fn install_never_changes_the_tasks_fsr_sees() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path();
    let root =
        "## start\n\n```bash\necho start\n```\n\n# Build\n\n## build\n\n```bash\necho b\n```\n";
    std::fs::write(p.join("fscripts.md"), root).unwrap();
    let (_, before, _) = fsr(p, &["list", "--plain"]);
    assert_eq!(fsr(p, &["agents", "install", "--no-hook"]).0, 0);
    assert_eq!(fsr(p, &["list", "--plain"]).1, before, "root task kept");
    assert_eq!(fsr(p, &["run", "start"]).0, 0);
    let f = read(p, "fscripts.md").unwrap();
    assert!(f.starts_with("## start"), "{f}");

    let odd = tempfile::tempdir().unwrap();
    let o = odd.path();
    let two = "- [Build](#build)\n<!-- end toc -->\n\n# Build\n\nSee `<!-- end toc -->`.\n\n## build\n\n```bash\nb\n```\n";
    std::fs::write(o.join("fscripts.md"), two).unwrap();
    let (code, out, _) = fsr(o, &["agents", "install", "--no-hook"]);
    assert_eq!(code, 1, "{out}");
    assert!(
        out.contains("! fscripts.md") && out.contains("by hand"),
        "{out}"
    );
    assert_eq!(read(o, "fscripts.md").unwrap(), two, "left alone");
    assert!(
        read(o, "AGENTS.md").is_some(),
        "the other files are still set up"
    );
}

#[test]
fn broken_markers_and_settings_are_left_for_the_user() {
    let d = project();
    let p = d.path();
    let broken = "# Team\n\n<!-- fsr:agents:start -->\nmy notes\n";
    std::fs::write(p.join("AGENTS.md"), broken).unwrap();
    let (code, out, _) = fsr(p, &["agents", "install", "--no-hook"]);
    assert_eq!(code, 1, "{out}");
    assert!(
        out.contains("! AGENTS.md") && out.contains("broken"),
        "{out}"
    );
    assert_eq!(read(p, "AGENTS.md").unwrap(), broken);
    let (_, status, _) = fsr(p, &["agents", "status", "--no-hook"]);
    assert!(
        status.contains("✗ AGENTS.md") && !status.contains("Ready"),
        "{status}"
    );

    std::fs::write(p.join("AGENTS.md"), "# Team\n").unwrap();
    assert_eq!(fsr(p, &["agents", "install", "--no-hook"]).0, 0);
    std::fs::create_dir_all(p.join(".claude")).unwrap();
    std::fs::write(p.join(".claude/settings.json"), "{oops").unwrap();
    let (code, out, _) = fsr(p, &["agents", "uninstall"]);
    assert_eq!(code, 1, "{out}");
    assert_eq!(
        read(p, "AGENTS.md").unwrap(),
        "# Team\n",
        "blocks still removed"
    );
    assert!(out.contains("remove the fsr hook entry by hand"), "{out}");
    assert_eq!(fsr(p, &["agents", "uninstall", "--no-hook"]).0, 0);
}

#[test]
fn yes_installs_without_a_terminal() {
    let d = project();
    let p = d.path();
    let (code, out, _) = fsr(p, &["agents", "--yes"]);
    assert_eq!(code, 0, "{out}");
    assert!(read(p, "AGENTS.md").is_some(), "{out}");
    let clash = tempfile::tempdir().unwrap();
    let c = clash.path();
    std::fs::write(
        c.join("fscripts.md"),
        "# Tools\n\n## agents\n\n```bash\necho swarm\n```\n",
    )
    .unwrap();
    let (_, out, _) = fsr(c, &["agents"]);
    assert!(out.contains("`fsr run agents`"), "{out}");
    assert!(read(c, "AGENTS.md").is_none(), "no install without --yes");
}

#[cfg(unix)]
#[test]
fn agents_md_linked_to_claude_md_gets_the_instructions_in_claude_md() {
    let d = project();
    let p = d.path();
    std::fs::write(p.join("CLAUDE.md"), "# Team rules\n").unwrap();
    std::os::unix::fs::symlink("CLAUDE.md", p.join("AGENTS.md")).unwrap();
    let (code, out, _) = fsr(p, &["agents", "install", "--no-hook"]);
    assert_eq!(code, 0, "{out}");
    let c = read(p, "CLAUDE.md").unwrap();
    assert!(c.contains("Run tasks with `fsr run <name>`"), "{c}");
    assert!(
        c.contains("\n@fscripts.md\n") && !c.contains("@AGENTS.md"),
        "{c}"
    );
    assert!(
        std::fs::symlink_metadata(p.join("AGENTS.md"))
            .unwrap()
            .file_type()
            .is_symlink()
    );
    let (_, status, _) = fsr(p, &["agents", "status", "--no-hook"]);
    assert!(status.contains("Ready"), "{status}");
}

#[test]
fn global_installs_only_the_user_hook() {
    let d = project();
    let p = d.path();
    let home = tempfile::tempdir().unwrap();
    let h = home.path();
    let before = snapshot(p);
    let (code, out, err) = fsr_env(p, h, &["agents", "install", "--global"], &[]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(
        out.contains("~/.claude/settings.json") && out.contains("created"),
        "{out}"
    );
    assert_eq!(snapshot(p), before, "no project files");
    let user = h.join(".claude/settings.json");
    let s: Value = serde_json::from_str(&std::fs::read_to_string(&user).unwrap()).unwrap();
    assert_eq!(
        s["hooks"]["SessionStart"][0]["hooks"][0]["command"],
        "fsr --agents-hook-global; exit 0"
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(&user).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600, "personal settings stay private");
    }
    let (_, again, _) = fsr_env(p, h, &["agents", "install", "--global"], &[]);
    assert!(again.contains("unchanged"), "{again}");
    let (_, status, _) = fsr_env(p, h, &["agents", "status", "--global"], &[]);
    assert!(status.contains("Ready: Claude Code shows"), "{status}");
    let (_, project, _) = fsr_env(p, h, &["agents", "status"], &[]);
    assert!(project.contains("global hook is on"), "{project}");

    let (code, _, err) = fsr_env(p, h, &["agents", "install", "--global", "--no-hook"], &[]);
    assert_eq!(code, 1);
    assert!(err.contains("--global only manages"), "{err}");

    assert_eq!(
        fsr_env(p, h, &["agents", "uninstall", "--global"], &[]).0,
        0
    );
    assert_eq!(
        std::fs::read_to_string(&user).unwrap(),
        "{}\n",
        "your settings file stays (it may be a dotfiles link target)"
    );
    assert!(
        h.join(".claude").is_dir(),
        "~/.claude itself is never removed"
    );

    let cfg = tempfile::tempdir().unwrap();
    let env = [("CLAUDE_CONFIG_DIR", cfg.path())];
    assert_eq!(fsr_env(p, h, &["agents", "install", "--global"], &env).0, 0);
    assert!(cfg.path().join("settings.json").exists());
    assert_eq!(
        std::fs::read_to_string(&user).unwrap(),
        "{}\n",
        "HOME left alone"
    );
}

#[test]
fn global_hook_defers_to_the_project_hook() {
    let d = project();
    let p = d.path();
    let home = tempfile::tempdir().unwrap();
    let h = home.path();
    let (_, json, _) = fsr_env(p, h, &["--agents-hook-global"], &[]);
    let v: Value = serde_json::from_str(&json).unwrap();
    assert!(
        v["systemMessage"]
            .as_str()
            .unwrap()
            .starts_with("fscripts.md ·")
    );
    fsr_env(p, h, &["agents", "install"], &[]);
    assert_eq!(
        fsr_env(p, h, &["--agents-hook-global"], &[]),
        (0, String::new(), String::new()),
        "the project hook shows it instead"
    );
    let (_, project, _) = fsr_env(p, h, &["--agents-hook"], &[]);
    let v: Value = serde_json::from_str(&project).unwrap();
    assert!(v["systemMessage"].as_str().unwrap().contains("Agent Guide"));
    let none = tempfile::tempdir().unwrap();
    assert_eq!(
        fsr_env(none.path(), h, &["--agents-hook-global"], &[]),
        (0, String::new(), String::new()),
        "no fscripts.md: silent"
    );
}

#[cfg(unix)]
#[test]
fn global_writes_through_a_dotfiles_symlink() {
    let d = project();
    let home = tempfile::tempdir().unwrap();
    let h = home.path();
    let dotfiles = tempfile::tempdir().unwrap();
    let target = dotfiles.path().join("claude-settings.json");
    std::fs::write(&target, "{\"model\": \"x\"}\n").unwrap();
    std::fs::create_dir_all(h.join(".claude")).unwrap();
    std::os::unix::fs::symlink(&target, h.join(".claude/settings.json")).unwrap();
    let (code, out, err) = fsr_env(d.path(), h, &["agents", "install", "--global"], &[]);
    assert_eq!(code, 0, "{out}{err}");
    let link = std::fs::symlink_metadata(h.join(".claude/settings.json")).unwrap();
    assert!(link.file_type().is_symlink(), "the dotfiles link stays");
    let s: Value = serde_json::from_str(&std::fs::read_to_string(&target).unwrap()).unwrap();
    assert_eq!(s["model"], "x");
    assert!(s["hooks"]["SessionStart"].is_array(), "{s}");
}

#[test]
fn settings_keep_their_key_order_and_get_a_backup() {
    let d = project();
    let p = d.path();
    std::fs::create_dir_all(p.join(".claude")).unwrap();
    // Keys in an order that sorting would change.
    let original =
        "{\n  \"zebra\": 1,\n  \"model\": \"x\",\n  \"alpha\": {\"b\": 1, \"a\": 2}\n}\n";
    std::fs::write(p.join(".claude/settings.json"), original).unwrap();
    let (code, _, err) = fsr(p, &["agents", "install"]);
    assert_eq!(code, 0, "{err}");
    let after = read(p, ".claude/settings.json").unwrap();
    let pos = |k: &str| {
        after
            .find(k)
            .unwrap_or_else(|| panic!("{k} missing in {after}"))
    };
    assert!(
        pos("\"zebra\"") < pos("\"model\"")
            && pos("\"model\"") < pos("\"alpha\"")
            && pos("\"alpha\"") < pos("\"hooks\""),
        "existing keys keep their order, the hook goes last: {after}"
    );
    assert!(pos("\"b\"") < pos("\"a\""), "nested order too: {after}");
    assert_eq!(
        read(p, ".claude/settings.json.bak").unwrap(),
        original,
        "the file as it was is kept beside it"
    );
    // A second install changes nothing, so it writes no new backup.
    std::fs::remove_file(p.join(".claude/settings.json.bak")).unwrap();
    assert_eq!(fsr(p, &["agents", "install"]).0, 0);
    assert!(read(p, ".claude/settings.json.bak").is_none());
}
