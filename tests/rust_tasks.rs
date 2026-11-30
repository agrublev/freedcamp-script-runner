//! End-to-end tests for what a task can do: arguments, `requires:`, `dir:`,
//! `env:`, variables, `.env` files, languages, `--dry-run`, `sources:`,
//! parent-folder lookup and nested files.
#![cfg(unix)]
use std::path::Path;
use std::process::Command;

const MD: &str = r#"```env
APP=web
PORT=3000
```

# Tasks

## strict

```bash
false
echo still-running
```

## relaxed

```bash noerrexit
false
echo still-running
```

## bashism

```bash
arr=(a b c); [[ 1 -eq 1 ]] && echo "second=${arr[1]}"
```

## multiline

```bash
pwd
X=1
echo "x=$X"
```

## nodeenv

```bash
echo "NODE_ENV=$NODE_ENV FSR_ENV=$FSR_ENV"
```

## args

```bash
echo "count=$# first=${1:-none} all=$*"
```

## greet

Says hello.

args: who, greeting=Hello

```bash
echo "$greeting, $who! rest=$*"
```

## templ

env: COLOR=blue

```bash
echo "{{APP}}:{{PORT}} {{COLOR}} {{UNKNOWN}} $APP"
```

## dotenv

```bash
echo "token=$TOKEN mode=$MODE app=$APP"
```

## where

dir: sub

```bash
basename "$PWD"
```

## clean

```bash
echo clean >> order.log
```

## compile

requires: clean

```bash
echo compile >> order.log
```

## bundle

requires: compile, clean

```bash
echo bundle >> order.log
```

## gen

sources: src/*.txt
generates: out.txt

```bash
cat src/*.txt > out.txt
echo ran >> gen.log
```

## tracked

sources: src/*.txt

```bash
echo ran >> tracked.log
```

## py

```python
import sys
print("py", sys.argv[1:])
```

## js

```javascript
console.log("js", process.argv.slice(2).join(","));
```

## jsfail

```javascript
const ok = 1;
throw new Error("boom");
```

## shebang

```text
#!/usr/bin/env bash
echo "shebang $1"
```

## data

```json
{"not": "runnable"}
```

## [env:staging]

## push

```bash
echo staging
```

## envmode

```bash
echo "mode=$MODE"
```

## [env:production]

## push

```bash
echo production
```
"#;

fn setup() -> tempfile::TempDir {
    let d = tempfile::tempdir().unwrap();
    std::fs::write(d.path().join("fscripts.md"), MD).unwrap();
    std::fs::create_dir_all(d.path().join("sub/deeper")).unwrap();
    std::fs::create_dir_all(d.path().join("src")).unwrap();
    std::fs::write(d.path().join("src/a.txt"), "a\n").unwrap();
    d
}

fn fsr_env(dir: &Path, args: &[&str], env: &[(&str, &str)]) -> (i32, String) {
    let mut c = Command::new(env!("CARGO_BIN_EXE_fsr"));
    c.args(args)
        .current_dir(dir)
        .env("HOME", dir)
        .env_remove("NODE_ENV")
        .env_remove("FSR_ENV")
        .env_remove("FSR_PIPEFAIL");
    for (k, v) in env {
        c.env(k, v);
    }
    let o = c.output().unwrap();
    (
        o.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&o.stdout).to_string() + &String::from_utf8_lossy(&o.stderr),
    )
}

fn fsr(dir: &Path, args: &[&str]) -> (i32, String) {
    fsr_env(dir, args, &[])
}

fn have(program: &str) -> bool {
    Command::new(program)
        .arg("--version")
        .output()
        .is_ok_and(|o| o.status.success())
}

#[test]
fn a_failing_line_stops_a_shell_task() {
    let d = setup();
    let (code, out) = fsr(d.path(), &["run", "strict"]);
    assert_eq!(code, 1, "{out}");
    assert!(!out.contains("still-running"), "{out}");
    assert_eq!(
        out.matches("failed with exit code 1").count(),
        1,
        "the failure is reported once: {out}"
    );
    assert!(!out.contains("Task Error"), "{out}");
    let (code, out) = fsr(d.path(), &["run", "relaxed"]);
    assert_eq!(code, 0, "noerrexit keeps the old behaviour: {out}");
    assert!(out.contains("still-running"), "{out}");
}

#[test]
fn bash_blocks_run_in_bash_and_later_lines_keep_their_equals_signs() {
    let d = setup();
    let (code, out) = fsr(d.path(), &["run", "bashism"]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("second=b"), "{out}");
    let (code, out) = fsr(d.path(), &["run", "multiline"]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("x=1"), "{out}");
}

#[test]
fn node_env_keeps_the_callers_value() {
    let d = setup();
    let (_, out) = fsr(d.path(), &["run", "nodeenv"]);
    assert!(
        out.contains("NODE_ENV=development FSR_ENV=development"),
        "{out}"
    );
    let (_, out) = fsr_env(d.path(), &["run", "nodeenv"], &[("NODE_ENV", "production")]);
    assert!(out.contains("NODE_ENV=production"), "{out}");
    let (_, out) = fsr_env(
        d.path(),
        &["--env", "staging", "run", "push"],
        &[("NODE_ENV", "production")],
    );
    assert!(out.contains("staging"), "{out}");
}

#[test]
fn tasks_take_arguments() {
    let d = setup();
    let (code, out) = fsr(d.path(), &["run", "args", "one", "two"]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("count=2 first=one all=one two"), "{out}");
    let (_, out) = fsr(d.path(), &["run", "args", "--", "--watch", "-e", "x"]);
    assert!(
        out.contains("count=3 first=--watch all=--watch -e x"),
        "{out}"
    );
    let (_, out) = fsr(d.path(), &["args", "bare", "shorthand"]);
    assert!(out.contains("count=2 first=bare"), "{out}");
    let (_, out) = fsr(d.path(), &["run", "args"]);
    assert!(out.contains("count=0 first=none"), "{out}");
}

#[test]
fn named_arguments_bind_by_position_or_name() {
    let d = setup();
    let (_, out) = fsr(d.path(), &["run", "greet", "Ada"]);
    assert!(out.contains("Hello, Ada! rest="), "{out}");
    let (_, out) = fsr(d.path(), &["run", "greet", "greeting=Hi", "Bob", "extra"]);
    assert!(out.contains("Hi, Bob! rest=extra"), "{out}");
    let (code, out) = fsr(d.path(), &["run", "greet"]);
    assert_eq!(code, 1, "{out}");
    assert!(
        out.contains("needs the argument 'who'")
            && out.contains("fsr run greet <who> [greeting=Hello]"),
        "{out}"
    );
    assert!(!out.contains("Task Started"), "nothing starts: {out}");
}

#[test]
fn variables_templates_and_dotenv() {
    let d = setup();
    let (_, out) = fsr(d.path(), &["run", "templ"]);
    assert!(out.contains("web:3000 blue {{UNKNOWN}} web"), "{out}");
    let (_, out) = fsr_env(d.path(), &["run", "templ"], &[("APP", "cli")]);
    assert!(
        out.contains("web:3000 blue {{UNKNOWN}} cli"),
        "an inherited variable wins in the environment: {out}"
    );
    std::fs::write(d.path().join(".env"), "TOKEN=abc\nMODE=base\n").unwrap();
    std::fs::write(d.path().join(".env.staging"), "MODE=staging\n").unwrap();
    let (_, out) = fsr(d.path(), &["run", "dotenv"]);
    assert!(out.contains("token=abc mode=base app=web"), "{out}");
    let (_, out) = fsr_env(d.path(), &["run", "dotenv"], &[("TOKEN", "real")]);
    assert!(
        out.contains("token=real"),
        "the real environment wins: {out}"
    );
    let (_, out) = fsr_env(d.path(), &["run", "dotenv"], &[("FSR_NO_DOTENV", "1")]);
    assert!(out.contains("token= mode= app=web"), "{out}");
    let (_, out) = fsr(d.path(), &["--env", "staging", "run", "envmode"]);
    assert!(
        out.contains("mode=staging"),
        ".env.<profile> is loaded: {out}"
    );
}

#[test]
fn requires_runs_dependencies_once_and_first() {
    let d = setup();
    let (code, out) = fsr(d.path(), &["run", "bundle"]);
    assert_eq!(code, 0, "{out}");
    assert_eq!(
        std::fs::read_to_string(d.path().join("order.log")).unwrap(),
        "clean\ncompile\nbundle\n"
    );
    std::fs::remove_file(d.path().join("order.log")).unwrap();
    assert_eq!(fsr(d.path(), &["run-p", "bundle", "compile"]).0, 0);
    assert_eq!(
        std::fs::read_to_string(d.path().join("order.log")).unwrap(),
        "clean\ncompile\nbundle\n",
        "run-p finishes shared dependencies first"
    );
}

#[test]
fn dir_sets_the_working_folder() {
    let d = setup();
    let (code, out) = fsr(d.path(), &["run", "where"]);
    assert_eq!(code, 0, "{out}");
    assert!(out.lines().any(|l| l == "sub"), "{out}");
}

#[test]
fn dry_run_prints_and_runs_nothing() {
    let d = setup();
    let (code, out) = fsr(d.path(), &["run", "bundle", "--dry-run"]);
    assert_eq!(code, 0, "{out}");
    assert!(!d.path().join("order.log").exists());
    for want in [
        "clean  (",
        "compile  (",
        "bundle  (",
        "runs with: bash -e -c",
        "echo bundle >> order.log",
    ] {
        assert!(out.contains(want), "missing {want:?} in {out}");
    }
    let (_, out) = fsr(d.path(), &["run", "greet", "--dry-run", "Ada", "Hi", "x"]);
    assert!(
        out.contains("who=Ada") && out.contains("arguments: x"),
        "{out}"
    );
    std::fs::write(d.path().join(".env"), "TOKEN=topsecret\n").unwrap();
    let (_, out) = fsr(d.path(), &["run", "dotenv", "--dry-run"]);
    assert!(
        out.contains("TOKEN=<from .env>") && !out.contains("topsecret"),
        ".env values are not printed: {out}"
    );
}

#[test]
fn sources_skip_a_task_that_is_up_to_date() {
    let d = setup();
    let runs = |f: &str| {
        std::fs::read_to_string(d.path().join(f))
            .map(|s| s.lines().count())
            .unwrap_or(0)
    };
    assert_eq!(fsr(d.path(), &["run", "gen"]).0, 0);
    let (code, out) = fsr(d.path(), &["run", "gen"]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("gen is up to date"), "{out}");
    assert_eq!(runs("gen.log"), 1);
    assert_eq!(fsr(d.path(), &["run", "gen", "--force"]).0, 0);
    assert_eq!(runs("gen.log"), 2);
    std::fs::remove_file(d.path().join("out.txt")).unwrap();
    assert_eq!(fsr(d.path(), &["run", "gen"]).0, 0);
    assert_eq!(runs("gen.log"), 3, "a missing output runs the task");

    assert_eq!(fsr(d.path(), &["run", "tracked"]).0, 0);
    assert!(fsr(d.path(), &["run", "tracked"]).1.contains("up to date"));
    std::fs::write(d.path().join("src/b.txt"), "b\n").unwrap();
    assert_eq!(fsr(d.path(), &["run", "tracked"]).0, 0);
    assert_eq!(runs("tracked.log"), 2, "a new source runs the task again");
}

#[test]
fn other_languages_and_shebangs() {
    let d = setup();
    if have("python3") {
        let (code, out) = fsr(d.path(), &["run", "py", "a", "b"]);
        assert_eq!(code, 0, "{out}");
        assert!(out.contains("py ['a', 'b']"), "{out}");
    }
    let (code, out) = fsr(d.path(), &["run", "shebang", "works"]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("shebang works"), "{out}");
    let (code, out) = fsr(d.path(), &["run", "data"]);
    assert_eq!(code, 1, "{out}");
    assert!(
        out.contains("is a `json` block, which fsr can't run") && out.contains("Supported: bash"),
        "{out}"
    );
    assert!(!out.contains("Task Started"), "{out}");
}

#[test]
fn javascript_tasks_get_arguments_and_real_line_numbers() {
    if !have("node") {
        return;
    }
    let d = setup();
    let (code, out) = fsr(d.path(), &["run", "js", "a", "--b"]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("js a,--b"), "{out}");
    let (code, out) = fsr(d.path(), &["run", "jsfail"]);
    assert_eq!(code, 1, "{out}");
    let line = MD.lines().position(|l| l.contains("boom")).unwrap() + 1;
    assert!(
        out.contains(&format!(".mjs:{line}")),
        "the trace points at line {line} of fscripts.md: {out}"
    );
    assert!(out.contains("line numbers in the error above"), "{out}");
    let left: Vec<_> = std::fs::read_dir(d.path())
        .unwrap()
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().starts_with(".fsr-task-"))
        .collect();
    assert!(left.is_empty(), "the script file is removed: {left:?}");
}

#[test]
fn stale_script_files_are_swept() {
    if !have("node") {
        return;
    }
    let d = setup();
    // A file from a process that no longer exists (pid 1 is always alive; this one is not).
    let stale = d.path().join(".fsr-task-999999999-deadbeef.mjs");
    let alive = d.path().join(".fsr-task-1-deadbeef.mjs");
    std::fs::write(&stale, "").unwrap();
    std::fs::write(&alive, "").unwrap();
    assert_eq!(fsr(d.path(), &["run", "js"]).0, 0);
    assert!(!stale.exists(), "left by a dead fsr: removed");
    assert!(
        alive.exists(),
        "another running fsr may still need its file"
    );
}

#[test]
fn fscripts_md_is_found_in_a_parent_folder() {
    let d = setup();
    let deep = d.path().join("sub/deeper");
    let (code, out) = fsr(&deep, &["run", "where"]);
    assert_eq!(code, 0, "{out}");
    assert!(
        out.contains("(using ") && out.lines().any(|l| l == "sub"),
        "{out}"
    );
    let (_, out) = fsr_env(&deep, &["run", "args", "--dry-run"], &[]);
    assert!(
        out.contains(&format!("FSR_INVOCATION_DIR={}", deep.display())),
        "{out}"
    );
    let (code, out) = fsr(&deep, &["list", "--plain"]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("# Tasks"), "{out}");
}

#[test]
fn nested_files_run_with_a_folder_prefix() {
    let d = setup();
    std::fs::create_dir_all(d.path().join("packages/web")).unwrap();
    std::fs::write(
        d.path().join("packages/web/fscripts.md"),
        "# Web\n\n## dev\n\nStarts web.\n\n```bash\necho \"web in $(basename \"$PWD\")\"\n```\n",
    )
    .unwrap();
    let (code, out) = fsr(d.path(), &["run", "packages/web/dev"]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("web in web"), "{out}");
    let (_, out) = fsr(d.path(), &["list", "--plain", "--nested"]);
    assert!(
        out.contains("# packages/web/Web") && out.contains("packages/web/dev  Starts web."),
        "{out}"
    );
    let (_, out) = fsr(&d.path().join("packages/web"), &["list", "--plain"]);
    assert!(
        out.contains("# Web") && !out.contains("# Tasks"),
        "nearest file wins: {out}"
    );
}

#[test]
fn list_json_describes_every_task() {
    let d = setup();
    let (code, out) = fsr(d.path(), &["list", "--json"]);
    assert_eq!(code, 0, "{out}");
    let v: serde_json::Value = serde_json::from_str(&out).expect("pure JSON on stdout");
    assert_eq!(v["variables"], serde_json::json!(["APP", "PORT"]));
    assert_eq!(v["profiles"], serde_json::json!(["staging", "production"]));
    let tasks = v["tasks"].as_array().unwrap();
    let greet = tasks.iter().find(|t| t["name"] == "greet").unwrap();
    assert_eq!(greet["description"], "Says hello.");
    assert_eq!(greet["group"], "Tasks");
    assert_eq!(greet["run"], "fsr run greet");
    assert_eq!(
        greet["args"],
        serde_json::json!([
            {"name": "who", "default": null, "required": true},
            {"name": "greeting", "default": "Hello", "required": false},
        ])
    );
    let bundle = tasks.iter().find(|t| t["name"] == "bundle").unwrap();
    assert_eq!(bundle["requires"], serde_json::json!(["compile", "clean"]));
    let gen_task = tasks.iter().find(|t| t["name"] == "gen").unwrap();
    assert_eq!(gen_task["sources"], serde_json::json!(["src/*.txt"]));
    assert_eq!(gen_task["generates"], serde_json::json!(["out.txt"]));
    assert_eq!(
        tasks.iter().find(|t| t["name"] == "where").unwrap()["dir"],
        "sub"
    );
    assert!(
        v["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|w| w.as_str().unwrap().contains("'data' is a `json` block")),
        "{v}"
    );
    let (_, out) = fsr(d.path(), &["--env", "staging", "list", "--json"]);
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(v["env"], "staging");
    assert_eq!(v["tasks"].as_array().unwrap().len(), 2);
}

#[test]
fn missing_file_and_unknown_task_say_what_to_do() {
    let d = tempfile::tempdir().unwrap();
    for args in [&["list"][..], &["run", "x"], &[]] {
        let (code, out) = fsr(d.path(), args);
        assert_eq!(code, 1, "{args:?}: {out}");
        assert!(
            out.contains("No fscripts.md file found") && out.contains("fsr init"),
            "{args:?}: {out}"
        );
    }
    let d = setup();
    let (code, out) = fsr(d.path(), &["run", "bundel"]);
    assert_eq!(code, 1);
    assert!(
        out.contains("Task not found: bundel") && out.contains("Did you mean: bundle"),
        "{out}"
    );
    let (_, out) = fsr(d.path(), &["--env", "nope", "list"]);
    assert!(
        out.contains("No tasks are tagged for env 'nope'") && out.contains("staging, production"),
        "{out}"
    );
    let (code, out) = fsr(d.path(), &["run", "push"]);
    assert_eq!(code, 0, "{out}");
    assert!(
        out.contains("task 'push' is defined for staging, production") && out.contains("--env"),
        "running an ambiguous task warns: {out}"
    );
    std::fs::write(d.path().join("fscripts.md"), "").unwrap();
    let (code, out) = fsr(d.path(), &["list"]);
    assert_eq!(code, 0);
    assert!(out.contains("has no tasks yet"), "{out}");
}

#[test]
fn run_p_prefixes_every_line() {
    let d = tempfile::tempdir().unwrap();
    std::fs::write(
        d.path().join("fscripts.md"),
        "# G\n\n## one\n\n```bash\necho a1; echo a2; echo a3 >&2\n```\n\n## two\n\n```bash\necho b1; echo b2\n```\n",
    )
    .unwrap();
    let (code, out) = fsr(d.path(), &["run-p", "one", "two"]);
    assert_eq!(code, 0, "{out}");
    for line in ["[one] a1", "[one] a2", "[one] a3", "[two] b1", "[two] b2"] {
        assert!(out.lines().any(|l| l == line), "missing {line:?} in {out}");
    }
}

#[test]
fn init_creates_a_file_that_runs() {
    let d = tempfile::tempdir().unwrap();
    let (code, out) = fsr(d.path(), &["init"]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("Created fscripts.md"), "{out}");
    let (code, out) = fsr(d.path(), &["run", "hello:you", "Ada"]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("Hello, Ada!"), "{out}");
    let (code, out) = fsr(d.path(), &["init"]);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("--yes"), "the error names the way out: {out}");
    std::fs::write(
        d.path().join("justfile"),
        "# Run tests\ntest:\n    echo testing\n",
    )
    .unwrap();
    let (code, out) = fsr(d.path(), &["init", "-y"]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("1 task(s) from justfile"), "{out}");
    assert!(fsr(d.path(), &["run", "test"]).1.contains("testing"));
}

#[test]
fn generate_and_toc_file_explain_themselves_without_a_terminal() {
    let d = tempfile::tempdir().unwrap();
    let (code, out) = fsr(d.path(), &["generate"]);
    assert_eq!(code, 1);
    assert!(
        out.contains("no package.json") && out.contains("fsr init"),
        "{out}"
    );
    std::fs::write(
        d.path().join("package.json"),
        r#"{"scripts":{"build":"tsc","test:unit":"vitest run"}}"#,
    )
    .unwrap();
    assert_eq!(fsr(d.path(), &["generate"]).0, 0);
    let md = std::fs::read_to_string(d.path().join("fscripts.md")).unwrap();
    assert!(
        md.contains("# Build") && md.contains("Builds the project. Runs `tsc`."),
        "{md}"
    );
    assert!(!md.contains("First category of scripts"), "{md}");
    let (code, out) = fsr(d.path(), &["generate"]);
    assert_eq!(code, 1);
    assert!(
        out.contains("--yes") && !out.contains("not a terminal"),
        "{out}"
    );
    assert_eq!(fsr(d.path(), &["generate", "--yes"]).0, 0);
    let (code, out) = fsr(d.path(), &["toc-file"]);
    assert_eq!(code, 1);
    assert!(out.contains("fsr toc <file.md>"), "{out}");
}
