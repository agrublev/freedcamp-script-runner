//! Taskfile.yml (go-task) → tasks: `desc`, `cmds`, `deps`, `dir`, `env`,
//! `sources` and `generates` map one to one. Go template variables that are
//! plain top-level `vars:` become `{{NAME}}`.

use super::{Imported, ImportedTask};
use anyhow::{Context, Result, bail};
use yaml_rust2::{Yaml, YamlLoader};

fn scalar(y: &Yaml) -> Option<String> {
    match y {
        Yaml::String(s) => Some(s.clone()),
        Yaml::Integer(i) => Some(i.to_string()),
        Yaml::Real(r) => Some(r.clone()),
        Yaml::Boolean(b) => Some(b.to_string()),
        _ => None,
    }
}

fn pairs(y: &Yaml) -> Vec<(String, Option<String>)> {
    y.as_hash()
        .map(|h| {
            h.iter()
                .filter_map(|(k, v)| Some((k.as_str()?.to_string(), scalar(v))))
                .collect()
        })
        .unwrap_or_default()
}

fn strings(y: &Yaml) -> Vec<String> {
    match y {
        Yaml::Array(a) => a.iter().filter_map(scalar).collect(),
        other => scalar(other).into_iter().collect(),
    }
}

/// `{{.NAME}}` → `{{NAME}}` for known variables, `{{.CLI_ARGS}}` → `"$@"`.
fn convert(text: &str, vars: &[String], leftovers: &mut bool) -> String {
    let mut out = text.replace("{{.CLI_ARGS}}", "\"$@\"");
    for v in vars {
        for form in [format!("{{{{.{v}}}}}"), format!("{{{{ .{v} }}}}")] {
            out = out.replace(&form, &format!("{{{{{v}}}}}"));
        }
    }
    if out.contains("{{.") || out.contains("{{ .") {
        *leftovers = true;
    }
    out
}

pub fn import(text: &str) -> Result<Imported> {
    let docs = YamlLoader::load_from_str(text).context("parsing the Taskfile")?;
    let Some(doc) = docs.first() else {
        bail!("the Taskfile is empty");
    };
    let mut out = Imported::default();
    let mut names: Vec<String> = Vec::new();
    for section in ["vars", "env"] {
        for (k, v) in pairs(&doc[section]) {
            match v {
                Some(v) if !v.contains("{{") && crate::parse::is_ident(&k) => {
                    names.push(k.clone());
                    out.vars.push((k, v));
                }
                _ => out.notes.push(format!(
                    "variable `{k}` is computed in the Taskfile; set it by hand in the ```env block"
                )),
            }
        }
    }
    let Some(tasks) = doc["tasks"].as_hash() else {
        bail!("the Taskfile has no `tasks:`");
    };
    let mut leftovers = false;
    for (name, body) in tasks {
        let Some(name) = name.as_str() else { continue };
        let mut t = ImportedTask {
            name: name.to_string(),
            lang: "bash".into(),
            ..Default::default()
        };
        // A task can be a string, a list of commands, or a mapping.
        let cmds: Vec<&Yaml> = match body {
            Yaml::String(_) => vec![body],
            Yaml::Array(a) => a.iter().collect(),
            _ => {
                if body["internal"].as_bool() == Some(true) {
                    continue;
                }
                t.description = scalar(&body["desc"])
                    .or_else(|| scalar(&body["summary"]))
                    .unwrap_or_default()
                    .replace('\n', " ")
                    .trim()
                    .to_string();
                t.dir = scalar(&body["dir"]).map(|d| convert(&d, &names, &mut leftovers));
                t.env = pairs(&body["env"])
                    .into_iter()
                    .filter_map(|(k, v)| Some((k, convert(&v?, &names, &mut leftovers))))
                    .collect();
                t.sources = strings(&body["sources"]);
                t.generates = strings(&body["generates"]);
                t.requires = match &body["deps"] {
                    Yaml::Array(a) => a
                        .iter()
                        .filter_map(|d| scalar(d).or_else(|| scalar(&d["task"])))
                        .collect(),
                    _ => Vec::new(),
                };
                match (&body["cmds"], &body["cmd"]) {
                    (Yaml::Array(a), _) => a.iter().collect(),
                    (_, c @ Yaml::String(_)) => vec![c],
                    _ => Vec::new(),
                }
            }
        };
        let mut lines = Vec::new();
        for c in cmds {
            if let Some(s) = scalar(c) {
                lines.push(convert(&s, &names, &mut leftovers));
            } else if let Some(other) = scalar(&c["task"]) {
                lines.push(format!("fsr run {other}"));
            } else if let Some(s) = scalar(&c["cmd"]) {
                lines.push(convert(&s, &names, &mut leftovers));
            }
        }
        if lines.is_empty() {
            if t.requires.is_empty() {
                continue;
            }
            lines.push(format!("echo \"{name}: done\""));
        }
        t.script = lines.join("\n");
        out.push("Tasks", t);
    }
    if leftovers {
        out.notes.push(
            "some `{{.VAR}}` templates were left as they are: replace them with `{{NAME}}` variables or `args:`"
                .into(),
        );
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    const TASKFILE: &str = r#"version: '3'

vars:
  APP: web
  SHA:
    sh: git rev-parse HEAD

tasks:
  default: echo hi
  build:
    desc: Build the app
    dir: packages/{{.APP}}
    env:
      NODE_ENV: production
    sources:
      - src/**/*.ts
    generates:
      - dist/app.js
    cmds:
      - npm run build -- {{.CLI_ARGS}}
      - cmd: echo built {{.APP}}
  test:
    deps: [build, task: lint]
    cmds:
      - task: build
      - go test ./...
  lint:
    - golangci-lint run
  hidden:
    internal: true
    cmds: [echo no]
  release:
    cmds:
      - echo {{.SHA}}
"#;

    #[test]
    fn tasks_map_one_to_one() {
        let i = import(TASKFILE).unwrap();
        assert_eq!(i.vars, vec![("APP".to_string(), "web".to_string())]);
        let tasks = &i.groups[0].1;
        let names: Vec<&str> = tasks.iter().map(|t| t.name.as_str()).collect();
        assert_eq!(names, ["default", "build", "test", "lint", "release"]);
        let build = &tasks[1];
        assert_eq!(build.description, "Build the app");
        assert_eq!(build.dir.as_deref(), Some("packages/{{APP}}"));
        assert_eq!(
            build.env,
            vec![("NODE_ENV".to_string(), "production".to_string())]
        );
        assert_eq!(build.sources, ["src/**/*.ts"]);
        assert_eq!(build.generates, ["dist/app.js"]);
        assert_eq!(build.script, "npm run build -- \"$@\"\necho built {{APP}}");
        assert_eq!(tasks[2].requires, ["build", "lint"]);
        assert_eq!(tasks[2].script, "fsr run build\ngo test ./...");
        assert_eq!(tasks[3].script, "golangci-lint run");
        assert!(i.notes.iter().any(|n| n.contains("`SHA`")), "{:?}", i.notes);
        assert!(
            i.notes.iter().any(|n| n.contains("{{.VAR}}")),
            "{:?}",
            i.notes
        );
    }

    #[test]
    fn bad_taskfiles_are_errors() {
        assert!(import("").is_err());
        assert!(import("version: '3'\n").is_err());
        assert!(import("tasks: [\n").is_err());
    }
}
