//! Copy text to the clipboard (SPEC §6): an OSC 52 sequence to the terminal
//! (works over SSH and in most modern terminals) plus the first available
//! clipboard tool. The dashboard takes a [`Copier`], so tests inject a fake and
//! never touch the real clipboard.

use base64::Engine;
use std::io::Write;
use std::process::{Command, Stdio};

/// An injectable clipboard writer: returns whether the text was copied.
pub type Copier = Box<dyn FnMut(&str) -> bool>;

/// Clipboard tools tried in order: (program, arguments).
pub const TOOLS: [(&str, &[&str]); 4] = [
    ("pbcopy", &[]),
    ("wl-copy", &[]),
    ("xclip", &["-selection", "clipboard"]),
    ("clip.exe", &[]),
];

/// The OSC 52 "set clipboard" sequence for `text`. Inside tmux the sequence is
/// wrapped in a DCS passthrough so tmux forwards it to the outer terminal.
pub fn osc52(text: &str, tmux: bool) -> String {
    let b64 = base64::engine::general_purpose::STANDARD.encode(text.as_bytes());
    let seq = format!("\x1b]52;c;{b64}\x07");
    if tmux {
        format!("\x1bPtmux;\x1b{seq}\x1b\\")
    } else {
        seq
    }
}

/// Copy `text` with injected side effects (pure orchestration, unit-tested):
/// `write_osc` gets the OSC 52 bytes; `run_tool(program, args, text)` is tried
/// for each of [`TOOLS`] that `available` reports, stopping at the first
/// success. True when the OSC write or a tool succeeded.
pub fn copy_with(
    text: &str,
    tmux: bool,
    mut write_osc: impl FnMut(&[u8]) -> bool,
    available: impl Fn(&str) -> bool,
    mut run_tool: impl FnMut(&str, &[&str], &str) -> bool,
) -> bool {
    let osc_ok = write_osc(osc52(text, tmux).as_bytes());
    let tool_ok = TOOLS
        .iter()
        .filter(|(p, _)| available(p))
        .any(|(p, args)| run_tool(p, args, text));
    osc_ok || tool_ok
}

fn write_stdout(bytes: &[u8]) -> bool {
    let mut out = std::io::stdout();
    out.write_all(bytes).and_then(|()| out.flush()).is_ok()
}

fn pipe_to(program: &str, args: &[&str], text: &str) -> bool {
    let Ok(mut child) = Command::new(program)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
    else {
        return false;
    };
    let wrote = child
        .stdin
        .take()
        .is_some_and(|mut i| i.write_all(text.as_bytes()).is_ok());
    child.wait().is_ok_and(|s| s.success()) && wrote
}

/// Copy `text` to the real system clipboard. Never call this from tests.
pub fn copy(text: &str) -> bool {
    copy_with(
        text,
        std::env::var_os("TMUX").is_some(),
        write_stdout,
        |p| which::which(p).is_ok(),
        pipe_to,
    )
}

/// The real clipboard as a [`Copier`] (for production wiring only).
pub fn system_copier() -> Copier {
    Box::new(copy)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    #[test]
    fn osc52_encodes_base64() {
        assert_eq!(
            osc52("fsr run build", false),
            "\x1b]52;c;ZnNyIHJ1biBidWlsZA==\x07"
        );
        assert_eq!(osc52("", false), "\x1b]52;c;\x07");
        assert_eq!(osc52("hi", true), "\x1bPtmux;\x1b\x1b]52;c;aGk=\x07\x1b\\");
        // unicode is encoded as UTF-8
        assert_eq!(osc52("✓", false), "\x1b]52;c;4pyT\x07");
    }

    #[test]
    fn tries_tools_in_order_until_one_succeeds() {
        let calls = RefCell::new(Vec::new());
        let osc = RefCell::new(Vec::new());
        let ok = copy_with(
            "x",
            false,
            |b| {
                osc.borrow_mut().extend_from_slice(b);
                true
            },
            |p| p != "pbcopy",
            |p, args, text| {
                calls
                    .borrow_mut()
                    .push(format!("{p} {} <{text}>", args.join(" ")));
                p == "xclip"
            },
        );
        assert!(ok);
        assert_eq!(
            *calls.borrow(),
            ["wl-copy  <x>", "xclip -selection clipboard <x>"]
        );
        assert_eq!(osc.borrow().as_slice(), osc52("x", false).as_bytes());
    }

    #[test]
    fn reports_failure_only_when_everything_fails() {
        assert!(!copy_with("x", false, |_| false, |_| true, |_, _, _| false));
        assert!(copy_with("x", false, |_| true, |_| false, |_, _, _| false));
        assert!(copy_with("x", false, |_| false, |_| true, |_, _, _| true));
    }

    #[test]
    fn copier_alias_accepts_a_fake() {
        let log = std::rc::Rc::new(RefCell::new(Vec::<String>::new()));
        let l2 = log.clone();
        let mut fake: Copier = Box::new(move |t| {
            l2.borrow_mut().push(t.to_string());
            true
        });
        assert!(fake("fsr run build"));
        assert_eq!(*log.borrow(), ["fsr run build"]);
    }
}
