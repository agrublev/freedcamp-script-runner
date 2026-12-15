//! A pseudo-terminal harness for the real `fsr` binary (Unix only): spawn in
//! a temp project with a temp `HOME`, wait for text (never a blind sleep
//! before output), press keys, send signals, read the exit code.
//! Never press `y` on a dashboard or list screen (real clipboard).
#![cfg(unix)]

use std::io::{Read, Write};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub const ESC: &[u8] = b"\x1b";
pub const ENTER: &[u8] = b"\r";
/// Drawn once per menu frame sequence (left pane title).
pub const MENU: &str = "CATEGORIES";
pub const BYE: &str = "See you soon!";
/// Shown after a signal restores the terminal.
pub const CURSOR_SHOW: &str = "\x1b[?25h";
pub const CURSOR_HIDE: &str = "\x1b[?25l";

pub struct Pty {
    pub child: Child,
    writer: std::fs::File,
    out: Arc<Mutex<Vec<u8>>>,
    pub dir: tempfile::TempDir,
}

/// The standard temp project: `fscripts.md` and `package.json`.
pub fn project() -> tempfile::TempDir {
    let d = tempfile::tempdir().unwrap();
    std::fs::write(
        d.path().join("fscripts.md"),
        "# Main\n\n## hello\n\nSays hello\n\n```bash\necho HELLO_RAN\n```\n\n## other\n\nAnother task\n\n```bash\necho OTHER_RAN\n```\n",
    )
    .unwrap();
    std::fs::write(
        d.path().join("package.json"),
        r#"{"name":"demo","version":"1.0.0","scripts":{"hello":"echo hi"}}"#,
    )
    .unwrap();
    d
}

pub fn spawn(args: &[&str]) -> Pty {
    spawn_in(project(), args, &[])
}

/// Spawn `fsr args` in `dir` (also its `HOME`) on a 100x30 pty.
pub fn spawn_in(dir: tempfile::TempDir, args: &[&str], env: &[(&str, &str)]) -> Pty {
    let ws = nix::pty::Winsize {
        ws_row: 30,
        ws_col: 100,
        ws_xpixel: 0,
        ws_ypixel: 0,
    };
    let pty = nix::pty::openpty(Some(&ws), None).unwrap();
    let slave = || Stdio::from(pty.slave.try_clone().unwrap());
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_fsr"));
    cmd.args(args)
        .current_dir(dir.path())
        .env("HOME", dir.path())
        .env("FSR_NO_NUDGE", "1")
        .env("TERM", "xterm-256color")
        .env_remove("FSR_SECRET");
    for (k, v) in env {
        cmd.env(k, v);
    }
    let child = cmd
        .stdin(slave())
        .stdout(slave())
        .stderr(slave())
        .spawn()
        .unwrap();
    drop(pty.slave);
    let writer = std::fs::File::from(pty.master.try_clone().unwrap());
    let out = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&out);
    std::thread::spawn(move || {
        let mut f = std::fs::File::from(pty.master);
        let mut buf = [0u8; 8192];
        while let Ok(n) = f.read(&mut buf) {
            if n == 0 {
                break;
            }
            sink.lock().unwrap().extend_from_slice(&buf[..n]);
        }
    });
    Pty {
        child,
        writer,
        out,
        dir,
    }
}

impl Pty {
    pub fn path(&self) -> &Path {
        self.dir.path()
    }
    pub fn text(&self) -> String {
        String::from_utf8_lossy(&self.out.lock().unwrap()).into_owned()
    }
    pub fn count(&self, needle: &str) -> usize {
        self.text().matches(needle).count()
    }
    /// Wait until `needle` has been printed at least `n` times.
    pub fn wait_for(&self, needle: &str, n: usize) {
        let t = Instant::now();
        while self.count(needle) < n {
            assert!(
                t.elapsed() < Duration::from_secs(15),
                "timed out waiting for {n}x {needle:?}:\n{}",
                self.text()
            );
            std::thread::sleep(Duration::from_millis(20));
        }
        // let the frame finish and the event loop start reading
        std::thread::sleep(Duration::from_millis(150));
    }
    pub fn press(&mut self, bytes: &[u8]) {
        self.writer.write_all(bytes).unwrap();
        self.writer.flush().unwrap();
        std::thread::sleep(Duration::from_millis(150));
    }
    pub fn exit_code(&mut self) -> Option<i32> {
        let t = Instant::now();
        loop {
            if let Some(s) = self.child.try_wait().unwrap() {
                // let the reader drain what is left
                std::thread::sleep(Duration::from_millis(100));
                return s.code();
            }
            if t.elapsed() > Duration::from_secs(15) {
                let _ = self.child.kill();
                panic!("fsr did not exit:\n{}", self.text());
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }
    pub fn signal(&self, sig: nix::sys::signal::Signal) {
        let pid = nix::unistd::Pid::from_raw(self.child.id() as i32);
        nix::sys::signal::kill(pid, sig).unwrap();
    }
}
