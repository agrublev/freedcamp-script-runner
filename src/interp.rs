//! Which program runs a code block, chosen by its fence language.

/// How the script reaches the program.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Kind {
    /// `sh -e -c <script> <task> <args…>`: the arguments are `$1`, `$@`.
    Shell,
    /// `<program> <flag> <script> [--] <args…>`
    Inline { flag: &'static str, dashes: bool },
    /// A hidden file in the task's folder, so relative imports and
    /// `node_modules` resolve as they do for the project's own files.
    ProjectFile(&'static str),
    /// A file in the system temp folder.
    TempFile(&'static str),
}

/// A program and the arguments it takes before the script.
pub type Program = (&'static str, &'static [&'static str]);

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Interp {
    /// Name shown to the user.
    pub name: &'static str,
    /// Tried in order; the first one on PATH runs the block.
    pub programs: &'static [Program],
    pub kind: Kind,
}

/// Fence languages fsr runs, for error messages and docs.
pub const SUPPORTED: &str = "bash, sh, zsh, fish, javascript (js), typescript (ts), python (py), \
ruby (rb), perl, php, lua, pwsh (powershell), cmd";

const fn inline(flag: &'static str, dashes: bool) -> Kind {
    Kind::Inline { flag, dashes }
}

/// The interpreter for a fence language. `None` language (a bare or indented
/// block) is `sh`, as it always was. `None` result: fsr can't run it.
pub fn lookup(lang: Option<&str>) -> Option<Interp> {
    let lang = lang.map(str::to_ascii_lowercase);
    let i = |name, programs, kind| Interp {
        name,
        programs,
        kind,
    };
    Some(match lang.as_deref().unwrap_or("sh") {
        "sh" | "shell" | "shellscript" | "console" | "terminal" => {
            i("sh", &[("sh", &[])], Kind::Shell)
        }
        "bash" => i("bash", &[("bash", &[])], Kind::Shell),
        "zsh" => i("zsh", &[("zsh", &[])], Kind::Shell),
        "fish" => i("fish", &[("fish", &[])], inline("-c", false)),
        "javascript" | "js" | "node" | "mjs" => {
            i("javascript", &[("node", &[])], Kind::ProjectFile("mjs"))
        }
        "cjs" => i("javascript", &[("node", &[])], Kind::ProjectFile("cjs")),
        "typescript" | "ts" | "mts" => i(
            "typescript",
            &[
                ("tsx", &[]),
                ("bun", &["run"]),
                ("deno", &["run", "-A"]),
                ("node", &["--experimental-strip-types"]),
            ],
            Kind::ProjectFile("mts"),
        ),
        "python" | "py" | "python3" => i(
            "python",
            &[("python3", &[]), ("python", &[])],
            inline("-c", false),
        ),
        "ruby" | "rb" => i("ruby", &[("ruby", &[])], inline("-e", true)),
        "perl" | "pl" => i("perl", &[("perl", &[])], inline("-e", true)),
        "php" => i("php", &[("php", &[])], inline("-r", true)),
        "lua" => i("lua", &[("lua", &[])], Kind::TempFile("lua")),
        "pwsh" | "powershell" | "ps1" => i(
            "pwsh",
            &[
                ("pwsh", &["-NoProfile", "-File"]),
                ("powershell", &["-NoProfile", "-File"]),
            ],
            Kind::TempFile("ps1"),
        ),
        "cmd" | "bat" | "batch" => i("cmd", &[("cmd", &["/C"])], Kind::TempFile("cmd")),
        _ => return None,
    })
}

/// The program named by a `#!` first line: `#!/usr/bin/env python3 -u` and
/// `#!/usr/bin/python3 -u` both give (`python3`, [`-u`]).
pub fn shebang(script: &str) -> Option<(String, Vec<String>)> {
    let line = script.strip_prefix("#!")?.lines().next()?;
    let mut words = line.split_whitespace();
    let first = words.next()?;
    let base = |p: &str| p.rsplit(['/', '\\']).next().unwrap_or(p).to_string();
    let program = if base(first) == "env" {
        // `env -S program args` passes the rest as arguments.
        let mut w = words.next()?;
        if w == "-S" {
            w = words.next()?;
        }
        base(w)
    } else {
        base(first)
    };
    Some((program, words.map(str::to_string).collect()))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn languages_map_to_programs() {
        assert_eq!(lookup(None).unwrap().name, "sh");
        assert_eq!(lookup(Some("Bash")).unwrap().programs[0].0, "bash");
        assert_eq!(lookup(Some("shell")).unwrap().kind, Kind::Shell);
        assert_eq!(
            lookup(Some("js")).unwrap().kind,
            Kind::ProjectFile("mjs"),
            "javascript runs from a file beside the task"
        );
        assert_eq!(lookup(Some("py")).unwrap().programs[0].0, "python3");
        assert_eq!(lookup(Some("ts")).unwrap().programs.len(), 4);
        for unsupported in ["json", "yaml", "rust", "text", "markdown"] {
            assert!(lookup(Some(unsupported)).is_none(), "{unsupported}");
        }
    }
    #[test]
    fn every_supported_name_resolves() {
        for name in SUPPORTED.split(',') {
            for n in name.replace(['(', ')'], " ").split_whitespace() {
                assert!(lookup(Some(n)).is_some(), "{n}");
            }
        }
    }
    #[test]
    fn shebang_programs() {
        let p = |s: &str| shebang(s).map(|(p, a)| format!("{p} {}", a.join(" ")));
        assert_eq!(p("#!/usr/bin/env python3\nprint(1)").unwrap(), "python3 ");
        assert_eq!(p("#!/bin/bash -eu\necho").unwrap(), "bash -eu");
        assert_eq!(p("#!/usr/bin/env -S deno run -A\n").unwrap(), "deno run -A");
        assert!(shebang("echo hi").is_none());
        assert!(shebang("#!\n").is_none());
    }
}
