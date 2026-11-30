//! `fsr run <task> --watch`: run the task, then run it again whenever a
//! watched file changes. The files are the task's `sources:` (and those of
//! the tasks it requires), or every file in its folder when it has none.
//! Changes are found by polling, so no file-watching service is needed.

use crate::project::{Unit, Workspace};
use crate::runner::{self, Mode, RunOpts};
use anyhow::Result;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

const POLL: Duration = Duration::from_millis(300);

/// One folder and the globs watched in it.
type Watched = (PathBuf, Vec<String>);

fn watched(units: &[Unit]) -> Vec<Watched> {
    let mut out: Vec<Watched> = Vec::new();
    for u in units {
        let base = crate::uptodate::base(u);
        let globs = if u.task.sources.is_empty() {
            vec!["**".to_string()]
        } else {
            u.task.sources.clone()
        };
        match out.iter_mut().find(|(b, _)| *b == base) {
            Some((_, g)) => g.extend(globs),
            None => out.push((base, globs)),
        }
    }
    out
}

fn snapshot(watched: &[Watched]) -> String {
    watched
        .iter()
        .map(|(base, globs)| crate::uptodate::fingerprint(base, globs))
        .collect::<Vec<_>>()
        .join(":")
}

fn say(opts: &RunOpts, msg: &str) {
    if opts.fancy {
        println!("\x1b[36m[watch]\x1b[0m {msg}");
    } else {
        println!("[watch] {msg}");
    }
}

/// What ended one run.
enum End {
    Done,
    Changed,
    Signal(usize),
}

#[cfg(unix)]
fn stop(r: &mut runner::Running) {
    runner::send(r.child.id(), nix::libc::SIGTERM, true);
    let deadline = Instant::now() + runner::GRACE;
    while matches!(r.child.try_wait(), Ok(None)) {
        if Instant::now() > deadline {
            runner::send(r.child.id(), nix::libc::SIGKILL, true);
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    let _ = r.child.wait();
}

#[cfg(not(unix))]
fn stop(r: &mut runner::Running) {
    let _ = r.child.kill();
    let _ = r.child.wait();
}

/// Run `units` in order; stop early when a file changes or fsr is signalled.
fn run_once(
    units: &[Unit],
    opts: &RunOpts,
    sig: &AtomicUsize,
    watched: &[Watched],
    seen: &mut String,
) -> Result<End> {
    for u in units {
        let mut r = match runner::spawn(u, opts, Mode::Group) {
            Ok(r) => r,
            Err(e) => {
                eprintln!("\x1b[1;31merror:\x1b[0m {e:#}");
                return Ok(End::Done);
            }
        };
        let mut last_check = Instant::now();
        loop {
            let s = sig.load(Ordering::SeqCst);
            if s != 0 {
                stop(&mut r);
                return Ok(End::Signal(s));
            }
            if let Ok(Some(st)) = r.child.try_wait() {
                let code = runner::exit_code(st);
                runner::report_end(&r, code, false, opts);
                if code != 0 {
                    return Ok(End::Done);
                }
                break;
            }
            if last_check.elapsed() >= POLL {
                last_check = Instant::now();
                let now = snapshot(watched);
                if now != *seen {
                    *seen = now;
                    say(
                        opts,
                        &format!("change detected, restarting {}", u.task.name),
                    );
                    stop(&mut r);
                    return Ok(End::Changed);
                }
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }
    Ok(End::Done)
}

pub fn watch(
    ws: &Workspace,
    name: &str,
    args: &[String],
    opts: &RunOpts,
    sig: &AtomicUsize,
) -> Result<i32> {
    let (mut units, roots) = runner::plan(ws, vec![runner::unit(ws, name, args)?])?;
    units.extend(roots);
    let watched = watched(&units);
    let what: Vec<String> = watched
        .iter()
        .map(|(b, g)| format!("{} ({})", b.display(), g.join(", ")))
        .collect();
    say(
        opts,
        &format!("watching {} — Ctrl-C stops", what.join("; ")),
    );
    let mut seen = snapshot(&watched);
    loop {
        match run_once(&units, opts, sig, &watched, &mut seen)? {
            End::Signal(s) => return Ok(128 + s as i32),
            End::Changed => continue,
            End::Done => {}
        }
        say(opts, "waiting for changes…");
        loop {
            let s = sig.load(Ordering::SeqCst);
            if s != 0 {
                return Ok(128 + s as i32);
            }
            std::thread::sleep(POLL);
            let now = snapshot(&watched);
            if now != seen {
                seen = now;
                break;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse::Task;
    use crate::project::Project;
    use std::rc::Rc;

    #[test]
    fn watches_sources_or_the_whole_folder() {
        let project = Rc::new(Project {
            root: PathBuf::from("/r"),
            ..Default::default()
        });
        let unit = |sources: &[&str], dir: Option<&str>| Unit {
            task: Task {
                sources: sources.iter().map(|s| s.to_string()).collect(),
                dir: dir.map(str::to_string),
                ..Default::default()
            },
            project: project.clone(),
            args: Vec::new(),
        };
        let w = watched(&[
            unit(&["src/**"], None),
            unit(&["Cargo.toml"], None),
            unit(&[], Some("web")),
        ]);
        assert_eq!(
            w,
            vec![
                (
                    PathBuf::from("/r"),
                    vec!["src/**".to_string(), "Cargo.toml".to_string()]
                ),
                (PathBuf::from("/r/web"), vec!["**".to_string()]),
            ]
        );
    }

    #[test]
    fn snapshot_sees_new_and_changed_files() {
        let d = tempfile::tempdir().unwrap();
        let w = vec![(d.path().to_path_buf(), vec!["**".to_string()])];
        let empty = snapshot(&w);
        std::fs::write(d.path().join("a.txt"), "1").unwrap();
        let one = snapshot(&w);
        assert_ne!(empty, one);
        std::fs::write(d.path().join("a.txt"), "22").unwrap();
        assert_ne!(one, snapshot(&w));
    }
}
