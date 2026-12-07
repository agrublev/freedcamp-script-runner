//! `fsr mcp`: a stdio MCP server (JSON-RPC 2.0, one message per line) that
//! lets AI agents list and run the tasks in fscripts.md.

use anyhow::Result;
use serde_json::{Value, json};
use std::io::{BufRead, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const PROTOCOL: &str = "2025-06-18";
const MAX_OUTPUT: usize = 100_000;

/// Where tasks come from and how they run (a trait so tests can fake runs).
pub trait Backend {
    fn list(&self) -> Result<Value>;
    /// (exit code, combined output)
    fn run(&self, task: &str, args: &[String]) -> Result<(i32, String)>;
}

/// The real backend: reads fscripts.md in `cwd`, runs tasks with `self_exe run`.
pub struct Fsr {
    pub cwd: PathBuf,
    pub self_exe: PathBuf,
}

impl Backend for Fsr {
    fn list(&self) -> Result<Value> {
        let file = self.cwd.join("fscripts.md");
        let md = std::fs::read_to_string(&file)
            .map_err(|_| anyhow::anyhow!("no fscripts.md in {}", self.cwd.display()))?;
        let p = crate::parse::parse(crate::parse::strip_toc(&md));
        Ok(crate::adopt::listing::tasks_json(&file, &md, &p.all_tasks))
    }
    fn run(&self, task: &str, args: &[String]) -> Result<(i32, String)> {
        let mut cmd = Command::new(&self.self_exe);
        cmd.arg("run")
            .arg(task)
            .args(if args.is_empty() { None } else { Some("--") })
            .args(args)
            .current_dir(&self.cwd)
            .env("NO_COLOR", "1")
            .env("FORCE_COLOR", "0")
            .env("FSR_NO_NUDGE", "1");
        run_with_timeout(cmd, timeout())
    }
}

/// `FSR_MCP_TIMEOUT` seconds (default 300): long-running tasks (dev servers,
/// watchers) are stopped so the server keeps answering.
fn timeout() -> Duration {
    std::env::var("FSR_MCP_TIMEOUT")
        .ok()
        .and_then(|v| v.parse::<u64>().ok())
        .filter(|n| *n > 0)
        .map_or(Duration::from_secs(300), Duration::from_secs)
}

/// Run `cmd`, capturing stdout+stderr; kill its process tree after `limit`.
pub fn run_with_timeout(mut cmd: Command, limit: Duration) -> Result<(i32, String)> {
    cmd.stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut cmd, 0);
    let mut child = cmd.spawn()?;
    let pipe = |r: Option<Box<dyn Read + Send>>| {
        std::thread::spawn(move || {
            let mut buf = Vec::new();
            if let Some(mut r) = r {
                let _ = r.read_to_end(&mut buf);
            }
            buf
        })
    };
    let out = pipe(
        child
            .stdout
            .take()
            .map(|p| Box::new(p) as Box<dyn Read + Send>),
    );
    let err = pipe(
        child
            .stderr
            .take()
            .map(|p| Box::new(p) as Box<dyn Read + Send>),
    );
    let started = Instant::now();
    let (code, timed_out) = loop {
        if let Some(st) = child.try_wait()? {
            break (st.code().unwrap_or(1), false);
        }
        if started.elapsed() >= limit {
            #[cfg(unix)]
            let _ = nix::sys::signal::killpg(
                nix::unistd::Pid::from_raw(child.id() as i32),
                nix::sys::signal::Signal::SIGKILL,
            );
            let _ = child.kill();
            let _ = child.wait();
            break (124, true);
        }
        std::thread::sleep(Duration::from_millis(50));
    };
    let mut text = String::from_utf8_lossy(&out.join().unwrap_or_default()).to_string();
    text.push_str(&String::from_utf8_lossy(&err.join().unwrap_or_default()));
    if timed_out {
        text.push_str(&format!(
            "\n[fsr mcp] stopped after {}s (FSR_MCP_TIMEOUT). Long-running tasks belong in a terminal.",
            limit.as_secs()
        ));
    }
    Ok((code, crate::toc::strip_ansi(&text)))
}

fn truncate(s: &str) -> String {
    if s.len() <= MAX_OUTPUT {
        return s.to_string();
    }
    let mut cut = s.len() - MAX_OUTPUT;
    while !s.is_char_boundary(cut) {
        cut += 1;
    }
    format!("…(first {cut} bytes cut)\n{}", &s[cut..])
}

fn tools() -> Value {
    json!([
        {
            "name": "list_tasks",
            "description": "List the tasks in this project's fscripts.md (name, category, description, script).",
            "inputSchema": {"type": "object", "properties": {}}
        },
        {
            "name": "run_task",
            "description": "Run one fscripts.md task with `fsr run <name>` and return its exit code and output. Use list_tasks first.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "name": {"type": "string", "description": "Task name, as list_tasks shows it"},
                    "args": {"type": "array", "items": {"type": "string"}, "description": "Extra arguments for a single-line task"}
                },
                "required": ["name"]
            }
        }
    ])
}

fn text_result(text: String, is_error: bool) -> Value {
    json!({"content": [{"type": "text", "text": text}], "isError": is_error})
}

fn call(b: &dyn Backend, params: &Value) -> Value {
    let args = &params["arguments"];
    match params["name"].as_str() {
        Some("list_tasks") => match b.list() {
            Ok(v) => text_result(serde_json::to_string_pretty(&v).unwrap_or_default(), false),
            Err(e) => text_result(format!("{e:#}"), true),
        },
        Some("run_task") => {
            let Some(name) = args["name"].as_str().filter(|n| !n.is_empty()) else {
                return text_result("`name` is required".into(), true);
            };
            let extra: Vec<String> = args["args"]
                .as_array()
                .map(|a| {
                    a.iter()
                        .filter_map(|x| x.as_str().map(String::from))
                        .collect()
                })
                .unwrap_or_default();
            match b.run(name, &extra) {
                Ok((code, out)) => {
                    text_result(format!("exit code {code}\n\n{}", truncate(&out)), code != 0)
                }
                Err(e) => text_result(format!("{e:#}"), true),
            }
        }
        other => text_result(format!("unknown tool: {}", other.unwrap_or("")), true),
    }
}

/// Answer one JSON-RPC message. None for notifications.
pub fn handle(b: &dyn Backend, msg: &Value) -> Option<Value> {
    let id = msg.get("id")?.clone();
    let method = msg["method"].as_str().unwrap_or("");
    let result = match method {
        "initialize" => json!({
            "protocolVersion": msg["params"]["protocolVersion"].as_str().unwrap_or(PROTOCOL),
            "capabilities": {"tools": {}},
            "serverInfo": {"name": "fsr", "version": env!("CARGO_PKG_VERSION")},
            "instructions": "Tasks come from fscripts.md. Call list_tasks, then run_task with a task name."
        }),
        "ping" => json!({}),
        "tools/list" => json!({"tools": tools()}),
        "tools/call" => call(b, &msg["params"]),
        _ => {
            return Some(json!({"jsonrpc": "2.0", "id": id,
                "error": {"code": -32601, "message": format!("method not found: {method}")}}));
        }
    };
    Some(json!({"jsonrpc": "2.0", "id": id, "result": result}))
}

/// Serve until stdin closes. Nothing but JSON-RPC goes to stdout.
pub fn serve(b: &dyn Backend, input: impl BufRead, mut out: impl Write) -> Result<()> {
    for line in input.lines() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        let reply = match serde_json::from_str::<Value>(&line) {
            Ok(msg) => handle(b, &msg),
            Err(e) => Some(json!({"jsonrpc": "2.0", "id": null,
                "error": {"code": -32700, "message": format!("parse error: {e}")}})),
        };
        if let Some(r) = reply {
            writeln!(out, "{r}")?;
            out.flush()?;
        }
    }
    Ok(())
}

/// `fsr mcp`.
pub fn cmd_mcp(cwd: &Path) -> Result<i32> {
    let b = Fsr {
        cwd: cwd.to_path_buf(),
        self_exe: std::env::current_exe().unwrap_or_else(|_| "fsr".into()),
    };
    serve(&b, std::io::stdin().lock(), std::io::stdout().lock())?;
    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    struct Fake;
    impl Backend for Fake {
        fn list(&self) -> Result<Value> {
            Ok(json!({"tasks": [{"name": "build"}]}))
        }
        fn run(&self, task: &str, args: &[String]) -> Result<(i32, String)> {
            Ok((
                i32::from(task != "build"),
                format!("ran {task} {}", args.join(" ")),
            ))
        }
    }
    fn rpc(input: &str) -> Vec<Value> {
        let mut out = Vec::new();
        serve(&Fake, input.as_bytes(), &mut out).unwrap();
        String::from_utf8(out)
            .unwrap()
            .lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect()
    }
    #[test]
    fn handshake_list_and_call() {
        let r = rpc(concat!(
            r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-03-26"}}"#,
            "\n",
            r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#,
            "\n",
            r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#,
            "\n",
            r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"run_task","arguments":{"name":"build","args":["--x"]}}}"#,
            "\n",
            r#"{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"run_task","arguments":{"name":"nope"}}}"#,
            "\n",
            r#"{"jsonrpc":"2.0","id":5,"method":"bogus"}"#,
            "\n",
            "not json\n",
        ));
        assert_eq!(r.len(), 6, "the notification gets no reply");
        assert_eq!(r[0]["result"]["protocolVersion"], "2025-03-26");
        assert_eq!(r[1]["result"]["tools"][1]["name"], "run_task");
        assert_eq!(r[2]["result"]["isError"], false);
        assert!(
            r[2]["result"]["content"][0]["text"]
                .as_str()
                .unwrap()
                .contains("ran build --x")
        );
        assert_eq!(r[3]["result"]["isError"], true);
        assert_eq!(r[4]["error"]["code"], -32601);
        assert_eq!(r[5]["error"]["code"], -32700);
    }
    #[cfg(unix)]
    #[test]
    fn timeout_kills_the_whole_tree() {
        let mut c = Command::new("sh");
        c.args(["-c", "echo started; sleep 30 & sleep 30"]);
        let t = Instant::now();
        let (code, out) = run_with_timeout(c, Duration::from_millis(300)).unwrap();
        assert_eq!(code, 124);
        assert!(
            out.contains("started") && out.contains("stopped after"),
            "{out}"
        );
        assert!(
            t.elapsed() < Duration::from_secs(5),
            "pipes closed: grandchild killed too"
        );
    }
    #[test]
    fn long_output_keeps_the_tail() {
        let s = "a".repeat(MAX_OUTPUT + 10) + "END";
        let t = truncate(&s);
        assert!(t.ends_with("END") && t.len() < s.len() + 40);
    }
}
