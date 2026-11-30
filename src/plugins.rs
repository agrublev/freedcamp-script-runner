//! JS plugin support for the Rust binary. User plugins stay JavaScript and run
//! inside `src/plugins/host.mjs` (embedded here), which mirrors the original
//! `lib/plugins/loader.js`: `.fsr/plugins/<name>/index.js`,
//! `node_modules/fscr-plugin-*/index.js` and extra roots in `FSR_PLUGIN_DIRS`.
//! Storage is the same `<cwd>/.fscr/<plugin>/storage.json`.
//! Node is only started when at least one plugin directory exists.
//!
//! Plugins that come with a folder (`.fsr/plugins`, `node_modules`) are code
//! from whoever wrote the repository, so they load only after the user trusts
//! that folder (`fsr plugins trust`, the prompt on a terminal,
//! `--allow-plugins` or `FSR_ALLOW_PLUGINS=1`). Trust is tied to a hash of the
//! plugin files: when they change, fsr asks again.

use crate::runner::Hooks;
use anyhow::{Context, Result, bail};
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::Mutex;
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::time::Duration;

pub const HOST_SRC: &str = include_str!("plugins/host.mjs");
const MARK: &str = "\u{1e}FSR ";

#[derive(Debug, Clone, Default, PartialEq)]
pub struct PluginInfo {
    pub name: String,
    pub description: String,
    pub source: String,
    pub runnable: bool,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct CommandInfo {
    pub name: String,
    pub description: String,
    pub aliases: Vec<String>,
    pub plugin: String,
    /// (long, short, type)
    pub options: Vec<(String, Option<char>, String)>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Listing {
    pub plugins: Vec<PluginInfo>,
    pub commands: Vec<CommandInfo>,
}

/// Set once by [`gate`]: may this run load the folder's own plugins?
static PROJECT_PLUGINS: std::sync::OnceLock<bool> = std::sync::OnceLock::new();

fn project_plugins_allowed() -> bool {
    PROJECT_PLUGINS.get().copied().unwrap_or(false)
}

/// Plugin roots that belong to the folder (as opposed to `FSR_PLUGIN_DIRS`,
/// which the user set).
fn project_roots(cwd: &Path) -> Vec<(PathBuf, Option<&'static str>)> {
    vec![
        (cwd.join(".fsr").join("plugins"), None),
        (cwd.join("node_modules"), Some("fscr-plugin-")),
    ]
}

fn roots(cwd: &Path) -> Vec<(PathBuf, Option<&'static str>)> {
    let mut v: Vec<(PathBuf, Option<&'static str>)> = std::env::var_os("FSR_PLUGIN_DIRS")
        .map(|s| std::env::split_paths(&s).map(|p| (p, None)).collect())
        .unwrap_or_default();
    if project_plugins_allowed() {
        v.extend(project_roots(cwd));
    }
    v
}

/// Folders of the plugins that come with `cwd`.
pub fn project_plugin_dirs(cwd: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for (root, prefix) in project_roots(cwd) {
        let Ok(rd) = std::fs::read_dir(&root) else {
            continue;
        };
        for e in rd.filter_map(|e| e.ok()) {
            let n = e.file_name().to_string_lossy().to_string();
            if prefix.is_none_or(|p| n.starts_with(p)) && e.path().join("index.js").is_file() {
                out.push(e.path());
            }
        }
    }
    out.sort();
    out
}

/// Hash of every file of the folder's plugins; `None` when it has none.
pub fn fingerprint(cwd: &Path) -> Option<String> {
    let dirs = project_plugin_dirs(cwd);
    if dirs.is_empty() {
        return None;
    }
    use sha2::{Digest, Sha256};
    let mut h = Sha256::new();
    for dir in dirs {
        let mut files: Vec<PathBuf> = walkdir::WalkDir::new(&dir)
            .max_depth(6)
            .into_iter()
            .filter_entry(|e| e.file_name() != "node_modules")
            .filter_map(|e| e.ok())
            .filter(|e| e.file_type().is_file())
            .map(|e| e.into_path())
            .collect();
        files.sort();
        for f in files {
            h.update(
                f.strip_prefix(cwd)
                    .unwrap_or(&f)
                    .to_string_lossy()
                    .as_bytes(),
            );
            h.update([0]);
            h.update(std::fs::read(&f).unwrap_or_default());
            h.update([0]);
        }
    }
    Some(hex::encode(h.finalize()))
}

fn trust_store() -> PathBuf {
    crate::cache::default_dir().join("trusted-plugins.json")
}

fn trust_key(cwd: &Path) -> String {
    std::fs::canonicalize(cwd)
        .unwrap_or_else(|_| cwd.to_path_buf())
        .to_string_lossy()
        .to_string()
}

/// True when the user trusted exactly these plugin files in this folder.
pub fn is_trusted(cwd: &Path) -> bool {
    let Some(fp) = fingerprint(cwd) else {
        return true;
    };
    crate::fsutil::read_json(&trust_store()).is_ok_and(|s| s[trust_key(cwd)] == fp.as_str())
}

fn set_trust(cwd: &Path, trusted: bool) -> Result<()> {
    let path = trust_store();
    let mut all = crate::fsutil::read_json(&path).unwrap_or_else(|_| json!({}));
    if !all.is_object() {
        all = json!({});
    }
    let key = trust_key(cwd);
    match (trusted, fingerprint(cwd)) {
        (true, Some(fp)) => all[key] = fp.into(),
        _ => {
            all.as_object_mut().unwrap().remove(&key);
        }
    }
    crate::fsutil::write_json(&path, &all)
}

fn names(dirs: &[PathBuf], cwd: &Path) -> String {
    dirs.iter()
        .map(|d| d.strip_prefix(cwd).unwrap_or(d).display().to_string())
        .collect::<Vec<_>>()
        .join(", ")
}

/// Decide, once per run, whether the folder's plugins may load. `allow` is
/// `--allow-plugins`; `can_ask` is true on a terminal.
pub fn gate(cwd: &Path, allow: bool, can_ask: bool) -> bool {
    *PROJECT_PLUGINS.get_or_init(|| {
        let dirs = project_plugin_dirs(cwd);
        if dirs.is_empty() {
            return true;
        }
        let env = std::env::var_os("FSR_ALLOW_PLUGINS").is_some_and(|v| !v.is_empty() && v != "0");
        if allow || env || is_trusted(cwd) {
            return true;
        }
        let list = names(&dirs, cwd);
        if can_ask && crate::ui::can_prompt() {
            eprintln!(
                "This folder has {} plugin(s) that run JavaScript on your machine with your permissions:\n  {list}",
                dirs.len()
            );
            let yes = dialoguer::Confirm::new()
                .with_prompt("Trust and load them? (fsr asks again if they change)")
                .default(false)
                .interact()
                .unwrap_or(false);
            if yes {
                if let Err(e) = set_trust(cwd, true) {
                    eprintln!("[fsr] couldn't save the trust setting: {e:#}");
                }
                return true;
            }
        }
        eprintln!(
            "[fsr] {} plugin(s) not loaded ({list}): this folder's plugins are not trusted yet. Read them, then run `fsr plugins trust` (or pass --allow-plugins, or set FSR_ALLOW_PLUGINS=1).",
            dirs.len()
        );
        false
    })
}

/// `fsr plugins trust | untrust | status`.
pub fn cmd_trust(cwd: &Path, action: &str) -> Result<i32> {
    let dirs = project_plugin_dirs(cwd);
    let list = names(&dirs, cwd);
    match action {
        "trust" => {
            if dirs.is_empty() {
                println!("No plugins in this folder: nothing to trust.");
                return Ok(0);
            }
            set_trust(cwd, true)?;
            println!(
                "Trusted {} plugin(s): {list}. fsr asks again if their files change.",
                dirs.len()
            );
        }
        "untrust" => {
            set_trust(cwd, false)?;
            println!("This folder's plugins will not load until you trust them again.");
        }
        "status" => {
            if dirs.is_empty() {
                println!("No plugins in this folder.");
            } else if is_trusted(cwd) {
                println!("Trusted: {list}");
            } else {
                println!(
                    "Not trusted (not loaded): {list}\nRun `fsr plugins trust` after reading them."
                );
            }
        }
        other => bail!("unknown action '{other}' (trust, untrust, status)"),
    }
    Ok(0)
}

/// True if any plugin entry (`<root>/<dir>/index.js`) exists — no Node needed.
pub fn has_plugins(cwd: &Path) -> bool {
    roots(cwd).iter().any(|(root, prefix)| {
        std::fs::read_dir(root)
            .map(|rd| {
                rd.filter_map(|e| e.ok()).any(|e| {
                    let n = e.file_name().to_string_lossy().to_string();
                    prefix.is_none_or(|p| n.starts_with(p)) && e.path().join("index.js").is_file()
                })
            })
            .unwrap_or(false)
    })
}

/// Write the embedded host once per content hash under ~/.fsr/.
pub fn host_path() -> Result<PathBuf> {
    let dir = crate::cache::default_dir();
    let p = dir.join(format!("plugin-host-{}.mjs", crate::hash::hash16(HOST_SRC)));
    if !p.exists() {
        crate::fsutil::write_atomic(&p, HOST_SRC.as_bytes())?;
    }
    Ok(p)
}

fn node(cwd: &Path, args: &[&str]) -> Result<Command> {
    let mut c = Command::new("node");
    c.arg(host_path()?)
        .args(args)
        .current_dir(cwd)
        // The password for `fsr encrypt` is none of a plugin's business.
        .env_remove("FSR_SECRET")
        .env(
            "FSR_PROJECT_PLUGINS",
            if project_plugins_allowed() { "1" } else { "0" },
        )
        .env("FSR_VERSION", env!("CARGO_PKG_VERSION"));
    Ok(c)
}

fn parse_listing(v: &Value) -> Listing {
    let s = |x: &Value| x.as_str().unwrap_or("").to_string();
    Listing {
        plugins: v["plugins"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|p| PluginInfo {
                name: s(&p["name"]),
                description: s(&p["description"]),
                source: s(&p["source"]),
                runnable: p["runnable"].as_bool().unwrap_or(false),
            })
            .collect(),
        commands: v["commands"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|c| CommandInfo {
                name: s(&c["name"]),
                description: s(&c["description"]),
                plugin: s(&c["plugin"]),
                aliases: c["aliases"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(s)
                    .collect(),
                options: c["options"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|o| parse_flags(&s(&o["flags"]), &s(&o["type"])))
                    .collect(),
            })
            .collect(),
    }
}

/// `"-n, --name <name>"` → ("name", Some('n'), type) like loader.js registerPluginCommands.
pub fn parse_flags(flags: &str, ty: &str) -> Option<(String, Option<char>, String)> {
    let long = flags
        .split(|c: char| c == ',' || c.is_whitespace())
        .find_map(|t| t.strip_prefix("--"))?
        .to_string();
    let short = flags
        .split(|c: char| c == ',' || c.is_whitespace())
        .find_map(|t| t.strip_prefix('-').filter(|r| r.len() == 1))
        .and_then(|r| r.chars().next());
    Some((
        long,
        short,
        if ty.is_empty() {
            "string".into()
        } else {
            ty.into()
        },
    ))
}

/// Run `host.mjs list`. Plugin init output passes through to stdout (as JS).
pub fn list(cwd: &Path) -> Result<Listing> {
    if !has_plugins(cwd) {
        return Ok(Listing::default());
    }
    let out = node(cwd, &["list"])?
        .stderr(Stdio::inherit())
        .output()
        .context("starting node for plugins")?;
    let text = String::from_utf8_lossy(&out.stdout);
    let mut listing = None;
    for line in text.lines() {
        match line.strip_prefix(MARK) {
            Some(j) => {
                listing = serde_json::from_str::<Value>(j)
                    .ok()
                    .map(|v| parse_listing(&v))
            }
            None => println!("{line}"),
        }
    }
    listing.context("plugin host returned no listing")
}

/// argv json for a plugin command from CLI args, typed by its options.
pub fn argv_json(cmd: &CommandInfo, args: &[String]) -> Value {
    let mut m = serde_json::Map::new();
    let mut pos = Vec::new();
    let mut i = 0;
    while i < args.len() {
        let a = &args[i];
        let (key, inline) = if let Some(l) = a.strip_prefix("--") {
            match l.split_once('=') {
                Some((k, v)) => (Some(k.to_string()), Some(v.to_string())),
                None => (Some(l.to_string()), None),
            }
        } else if let Some(sh) = a.strip_prefix('-').filter(|s| s.chars().count() == 1) {
            let c = sh.chars().next().unwrap();
            (
                cmd.options
                    .iter()
                    .find(|o| o.1 == Some(c))
                    .map(|o| o.0.clone())
                    .or(Some(sh.to_string())),
                None,
            )
        } else {
            pos.push(Value::String(a.clone()));
            i += 1;
            continue;
        };
        let key = key.unwrap();
        let boolean = cmd
            .options
            .iter()
            .find(|o| o.0 == key)
            .is_some_and(|o| o.2 == "boolean");
        let val = if let Some(v) = inline {
            Value::String(v)
        } else if boolean {
            Value::Bool(true)
        } else if let Some(next) = args.get(i + 1).filter(|n| !n.starts_with('-')) {
            i += 1;
            Value::String(next.clone())
        } else {
            Value::Bool(true)
        };
        if let Some((_, Some(sh), _)) = cmd.options.iter().find(|o| o.0 == key) {
            m.insert(sh.to_string(), val.clone());
        }
        m.insert(key, val);
        i += 1;
    }
    m.insert("_".into(), Value::Array(pos));
    Value::Object(m)
}

/// Run a plugin command (stdin/stdout inherited). Returns the exit code.
pub fn run_command(cwd: &Path, name: &str, argv: &Value) -> Result<i32> {
    let st = node(cwd, &["command", name, &argv.to_string()])?
        .status()
        .context("starting node for plugin command")?;
    Ok(crate::runner::exit_code(st))
}

/// Run a runnable plugin's `run()` (`fsr plugin <name>` / menu `plugin:<name>`).
pub fn run_plugin(cwd: &Path, name: &str) -> Result<i32> {
    let st = node(cwd, &["run", name])?
        .status()
        .context("starting node for plugin")?;
    Ok(crate::runner::exit_code(st))
}

/// A long-lived `host.mjs serve` process for firing hooks during task runs.
pub struct Host {
    inner: Mutex<HostInner>,
    pub listing: Listing,
}

struct HostInner {
    child: Child,
    stdin: ChildStdin,
    rx: Receiver<Value>,
    next: u64,
}

impl Host {
    /// Start the host if plugins exist; `None` means no Node process at all.
    pub fn start(cwd: &Path) -> Result<Option<Host>> {
        if !has_plugins(cwd) {
            return Ok(None);
        }
        let mut child = node(cwd, &["serve"])?
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()
            .context("starting plugin host")?;
        let stdin = child.stdin.take().unwrap();
        let stdout = child.stdout.take().unwrap();
        let (tx, rx) = channel();
        std::thread::spawn(move || {
            for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                match line.strip_prefix(MARK) {
                    Some(j) => {
                        if let Ok(v) = serde_json::from_str::<Value>(j) {
                            let _ = tx.send(v);
                        }
                    }
                    None => {
                        println!("{line}");
                    }
                }
            }
        });
        let ready = rx
            .recv_timeout(Duration::from_secs(30))
            .context("plugin host did not start")?;
        if ready["type"] != "ready" {
            bail!("unexpected plugin host message: {ready}");
        }
        Ok(Some(Host {
            listing: parse_listing(&ready),
            inner: Mutex::new(HostInner {
                child,
                stdin,
                rx,
                next: 0,
            }),
        }))
    }

    pub fn request(&self, op: &str, name: &str, data: Value) -> Result<()> {
        let mut g = self.inner.lock().unwrap();
        g.next += 1;
        let id = g.next;
        writeln!(
            g.stdin,
            "{}",
            json!({"id": id, "op": op, "name": name, "data": data})
        )?;
        g.stdin.flush()?;
        loop {
            match g.rx.recv_timeout(Duration::from_secs(60)) {
                Ok(v) if v["id"] == id => return Ok(()),
                Ok(_) => continue,
                Err(RecvTimeoutError::Timeout) => bail!("plugin hook '{name}' timed out"),
                Err(RecvTimeoutError::Disconnected) => bail!("plugin host exited"),
            }
        }
    }
}

impl Hooks for Host {
    fn fire(&self, name: &str, data: Value) {
        if let Err(e) = self.request("hook", name, data) {
            eprintln!("[hook:{name}] {e:#}");
        }
    }
}

impl Drop for Host {
    fn drop(&mut self) {
        if let Ok(mut g) = self.inner.lock() {
            let _ = writeln!(g.stdin, "{}", json!({"id": 0, "op": "exit"}));
            let _ = g.stdin.flush();
            for _ in 0..50 {
                if matches!(g.child.try_wait(), Ok(Some(_))) {
                    return;
                }
                std::thread::sleep(Duration::from_millis(20));
            }
            let _ = g.child.kill();
            let _ = g.child.wait();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn flags_and_argv() {
        assert_eq!(
            parse_flags("-n, --name <name>", ""),
            Some(("name".into(), Some('n'), "string".into()))
        );
        assert_eq!(
            parse_flags("--files", "string"),
            Some(("files".into(), None, "string".into()))
        );
        assert_eq!(parse_flags("-e, --enable", "boolean").unwrap().1, Some('e'));
        let cmd = CommandInfo {
            options: vec![
                ("name".into(), Some('n'), "string".into()),
                ("enable".into(), Some('e'), "boolean".into()),
            ],
            ..Default::default()
        };
        let a = |v: &[&str]| argv_json(&cmd, &v.iter().map(|s| s.to_string()).collect::<Vec<_>>());
        assert_eq!(a(&["-n", "Bob"])["name"], "Bob");
        assert_eq!(a(&["--name=Al", "x"])["_"], json!(["x"]));
        assert_eq!(a(&["-e", "pos"])["enable"], true);
        assert_eq!(a(&["-e", "pos"])["_"], json!(["pos"]));
    }
    #[test]
    fn no_plugins_means_no_node() {
        let d = tempfile::tempdir().unwrap();
        assert!(!has_plugins(d.path()));
        assert!(Host::start(d.path()).unwrap().is_none());
        assert_eq!(list(d.path()).unwrap(), Listing::default());
        std::fs::create_dir_all(d.path().join("node_modules/other")).unwrap();
        std::fs::write(d.path().join("node_modules/other/index.js"), "").unwrap();
        assert!(!has_plugins(d.path()), "only fscr-plugin-* packages count");
    }
    #[test]
    fn fingerprint_follows_the_plugin_files() {
        let d = tempfile::tempdir().unwrap();
        assert!(fingerprint(d.path()).is_none());
        assert!(is_trusted(d.path()), "nothing to trust");
        let dir = d.path().join(".fsr/plugins/p");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("index.js"), "export default {}").unwrap();
        let one = fingerprint(d.path()).unwrap();
        assert_eq!(project_plugin_dirs(d.path()), std::slice::from_ref(&dir));
        std::fs::write(dir.join("helper.js"), "x").unwrap();
        let two = fingerprint(d.path()).unwrap();
        assert_ne!(one, two, "any file of the plugin counts");
        std::fs::write(dir.join("index.js"), "export default {evil: 1}").unwrap();
        assert_ne!(two, fingerprint(d.path()).unwrap());
        assert!(
            !has_plugins(d.path()),
            "a folder's plugins don't count until the gate allows them"
        );
    }
}
