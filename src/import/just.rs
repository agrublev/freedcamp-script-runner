//! justfile → tasks. Recipes become tasks, `#` comments above them become
//! descriptions, parameters become `args:`, dependencies become `requires:`.
//! `{{name}}` keeps working because fsr fills the same placeholders.

use super::{Imported, ImportedTask};
use crate::parse::is_ident;

fn unquote(v: &str) -> Option<String> {
    let v = v.trim();
    for q in ['"', '\''] {
        if v.len() >= 2 && v.starts_with(q) && v.ends_with(q) && v.matches(q).count() == 2 {
            return Some(v[1..v.len() - 1].to_string());
        }
    }
    // Bare words are fine; expressions (backticks, `+`, function calls) are not.
    (!v.is_empty()
        && v.chars()
            .all(|c| c.is_ascii_alphanumeric() || "._-/:".contains(c)))
    .then(|| v.to_string())
}

fn recipe_name(s: &str) -> bool {
    !s.is_empty()
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

/// `name param other="x" +rest: dep1 dep2` → (name, params, deps).
fn header(line: &str) -> Option<(String, Vec<String>, Vec<String>)> {
    let line = line.strip_prefix('@').unwrap_or(line);
    let colon = line.find(':')?;
    if line[colon..].starts_with(":=") {
        return None;
    }
    let mut left = line[..colon].split_whitespace();
    let name = left.next()?.to_string();
    if !recipe_name(&name) {
        return None;
    }
    let params: Vec<String> = left.map(str::to_string).collect();
    let deps = line[colon + 1..]
        .split('#')
        .next()
        .unwrap_or("")
        .split_whitespace()
        .filter(|d| *d != "&&")
        .map(|d| d.trim_matches(['(', ')']).to_string())
        .filter(|d| recipe_name(d))
        .collect();
    Some((name, params, deps))
}

fn body(lines: &[&str]) -> String {
    let indent = lines
        .iter()
        .filter(|l| !l.trim().is_empty())
        .map(|l| l.len() - l.trim_start().len())
        .min()
        .unwrap_or(0);
    let shebang = lines
        .iter()
        .find(|l| !l.trim().is_empty())
        .is_some_and(|l| l.trim_start().starts_with("#!"));
    let mut out: Vec<String> = lines
        .iter()
        .map(|l| {
            let l = if l.len() >= indent {
                &l[indent..]
            } else {
                l.trim()
            };
            if shebang {
                return l.to_string();
            }
            // `@` hides the echo and `-` ignores the exit code in just.
            let quiet = l.strip_prefix('@').unwrap_or(l);
            match quiet.strip_prefix('-') {
                Some(cmd) if !cmd.starts_with('-') => {
                    format!(
                        "{} || true",
                        cmd.strip_prefix('@').unwrap_or(cmd).trim_start()
                    )
                }
                _ => quiet.to_string(),
            }
        })
        .collect();
    while out.last().is_some_and(|l| l.trim().is_empty()) {
        out.pop();
    }
    out.join("\n")
}

pub fn import(text: &str) -> Imported {
    let mut out = Imported::default();
    let lines: Vec<&str> = text.lines().collect();
    let mut doc: Vec<String> = Vec::new();
    // A [group(…)] attribute names the group of the next recipe only.
    let mut group: Option<String> = None;
    let mut i = 0;
    while i < lines.len() {
        let line = lines[i];
        let t = line.trim();
        i += 1;
        if t.is_empty() {
            doc.clear();
            continue;
        }
        if let Some(c) = t.strip_prefix('#') {
            if !t.starts_with("#!") {
                doc.push(c.trim().to_string());
            }
            continue;
        }
        if t.starts_with('[') {
            // [group('name')] / [group: 'name']; other attributes are dropped.
            if let Some(rest) = t.strip_prefix("[group") {
                let name: String = rest
                    .trim_matches(|c: char| "()[]: ".contains(c))
                    .trim_matches(['"', '\''])
                    .to_string();
                if !name.is_empty() {
                    group = Some(name);
                }
            }
            continue;
        }
        if line.starts_with([' ', '\t']) {
            continue;
        }
        // name := value (optionally `export`)
        if let Some((k, v)) = t.split_once(":=") {
            let k = k.trim().strip_prefix("export ").unwrap_or(k.trim()).trim();
            if is_ident(k) {
                match unquote(v) {
                    Some(v) => out.vars.push((k.to_string(), v)),
                    None => out.notes.push(format!(
                        "variable `{k}` is computed in the justfile; set it by hand in the ```env block"
                    )),
                }
                doc.clear();
                continue;
            }
        }
        if ["set ", "import ", "mod ", "alias ", "export "]
            .iter()
            .any(|p| t.starts_with(p))
        {
            doc.clear();
            continue;
        }
        let Some((name, params, deps)) = header(line) else {
            doc.clear();
            continue;
        };
        let mut block: Vec<&str> = Vec::new();
        while i < lines.len() && (lines[i].starts_with([' ', '\t']) || lines[i].trim().is_empty()) {
            block.push(lines[i]);
            i += 1;
        }
        let mut script = body(&block);
        let mut args = Vec::new();
        for p in &params {
            if let Some(rest) = p.strip_prefix(['+', '*']) {
                // Variadic parameters are whatever is left on the command line.
                let rest = rest.split('=').next().unwrap_or(rest);
                for form in [format!("{{{{{rest}}}}}"), format!("{{{{ {rest} }}}}")] {
                    script = script.replace(&form, "\"$@\"");
                }
                continue;
            }
            match p.split_once('=') {
                Some((n, d)) => args.push(format!("{n}={}", d.trim_matches(['"', '\'']))),
                None => args.push(p.trim_start_matches('$').to_string()),
            }
        }
        if script.trim().is_empty() {
            if deps.is_empty() {
                doc.clear();
                continue;
            }
            script = format!("echo \"{name}: done\"");
        }
        out.push(
            group.take().as_deref().unwrap_or("Tasks"),
            ImportedTask {
                name,
                description: doc.join(" "),
                requires: deps,
                args,
                lang: "bash".into(),
                script,
                ..Default::default()
            },
        );
        doc.clear();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const JUSTFILE: &str = r#"set shell := ["bash", "-c"]

app := "web"
version := `git describe`

# Build the release binary
build:
    cargo build --release

# Run the tests
# for one package
test pkg="all": build
    @echo "testing {{pkg}}"
    cargo test -p {{ pkg }}

[group('ops')]
deploy target +flags: build test
    ./deploy.sh {{target}} {{flags}}

py:
    #!/usr/bin/env python3
    print("hi")

all: build test
"#;

    #[test]
    fn recipes_params_deps_and_docs() {
        let i = import(JUSTFILE);
        assert_eq!(i.vars, vec![("app".to_string(), "web".to_string())]);
        assert!(i.notes[0].contains("`version`"), "{:?}", i.notes);
        let tasks: Vec<&ImportedTask> = i.groups.iter().flat_map(|(_, t)| t).collect();
        let names: Vec<&str> = tasks.iter().map(|t| t.name.as_str()).collect();
        assert_eq!(names, ["build", "test", "py", "all", "deploy"]);
        assert_eq!(tasks[0].description, "Build the release binary");
        assert_eq!(tasks[0].script, "cargo build --release");
        assert_eq!(tasks[1].description, "Run the tests for one package");
        assert_eq!(tasks[1].args, ["pkg=all"]);
        assert_eq!(tasks[1].requires, ["build"]);
        assert_eq!(
            tasks[1].script,
            "echo \"testing {{pkg}}\"\ncargo test -p {{ pkg }}"
        );
        assert_eq!(tasks[2].script, "#!/usr/bin/env python3\nprint(\"hi\")");
        assert_eq!(tasks[3].requires, ["build", "test"]);
        assert_eq!(tasks[4].args, ["target"]);
        assert_eq!(tasks[4].script, "./deploy.sh {{target}} \"$@\"");
        assert_eq!(i.groups[1].0, "ops");
    }

    #[test]
    fn imported_justfile_is_a_valid_fscripts_file() {
        let md = super::super::render(&import(JUSTFILE));
        let p = crate::parse::parse(&md);
        assert_eq!(p.all_tasks.len(), 5);
        assert!(
            crate::parse::lint(&p).is_empty(),
            "{:?}",
            crate::parse::lint(&p)
        );
        let test = p.all_tasks.iter().find(|t| t.name == "test").unwrap();
        assert_eq!(test.requires, ["build"]);
        assert_eq!(test.args[0].default.as_deref(), Some("all"));
    }
}
