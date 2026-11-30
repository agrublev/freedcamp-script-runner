//! Variables for a task: `.env` files, named arguments and `{{NAME}}`
//! templating.

use crate::parse::{ArgSpec, Task, env_lines, is_ident};
use anyhow::{Result, bail};
use std::path::Path;

/// `.env`, then `.env.<profile>` on top. A missing file is skipped.
/// `FSR_NO_DOTENV=1` turns loading off.
pub fn load_dotenv(dir: &Path, profile: Option<&str>) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    if std::env::var_os("FSR_NO_DOTENV").is_some_and(|v| !v.is_empty() && v != "0") {
        return out;
    }
    let mut files = vec![dir.join(".env")];
    if let Some(p) = profile.filter(|p| !p.contains(['/', '\\'])) {
        files.push(dir.join(format!(".env.{p}")));
    }
    for f in files {
        let Ok(text) = std::fs::read_to_string(&f) else {
            continue;
        };
        for (k, v) in env_lines(&text) {
            match out.iter_mut().find(|(ek, _)| *ek == k) {
                Some(e) => e.1 = v,
                None => out.push((k, v)),
            }
        }
    }
    out
}

/// What the command line gave a task: its named arguments and what is left
/// for `$@`.
#[derive(Debug, Default, PartialEq)]
pub struct Bound {
    pub named: Vec<(String, String)>,
    pub rest: Vec<String>,
}

/// One-line usage, e.g. `fsr run deploy <target> [tag=latest]`.
pub fn usage(task: &Task) -> String {
    let args: Vec<String> = task
        .args
        .iter()
        .map(|a| match &a.default {
            Some(d) => format!("[{}={d}]", a.name),
            None => format!("<{}>", a.name),
        })
        .collect();
    format!("fsr run {} {}", task.name, args.join(" "))
        .trim_end()
        .to_string()
}

/// Match command-line words to the task's `args:`. `name=value` and
/// `--name=value` set an argument by name, other words fill the remaining
/// ones in order. Other `-flags` and everything after `--` are left for `$@`.
pub fn bind_args(task: &Task, args: &[String]) -> Result<Bound> {
    let specs: &[ArgSpec] = &task.args;
    if specs.is_empty() {
        return Ok(Bound {
            named: Vec::new(),
            rest: args.to_vec(),
        });
    }
    let mut values: Vec<Option<String>> = vec![None; specs.len()];
    let mut rest = Vec::new();
    let mut literal = false;
    for a in args {
        if literal {
            rest.push(a.clone());
            continue;
        }
        if a == "--" {
            literal = true;
            continue;
        }
        let by_name = a
            .strip_prefix("--")
            .unwrap_or(a)
            .split_once('=')
            .and_then(|(k, v)| Some((specs.iter().position(|s| s.name == k)?, v)));
        let flag = a.len() > 1 && a.starts_with('-');
        if let Some((i, v)) = by_name {
            values[i] = Some(v.to_string());
        } else if flag {
            rest.push(a.clone());
        } else if let Some(i) = values.iter().position(Option::is_none) {
            values[i] = Some(a.clone());
        } else {
            rest.push(a.clone());
        }
    }
    let mut named = Vec::new();
    for (spec, value) in specs.iter().zip(values) {
        match value.or_else(|| spec.default.clone()) {
            Some(v) => named.push((spec.name.clone(), v)),
            None => bail!(
                "task '{}' needs the argument '{}'\n  usage: {}",
                task.name,
                spec.name,
                usage(task)
            ),
        }
    }
    Ok(Bound { named, rest })
}

/// Replace `{{NAME}}` with its value. Names fsr doesn't know stay as they
/// are, so Go or Docker templates in a script are left alone.
pub fn template(text: &str, vars: &[(String, String)]) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(i) = rest.find("{{") {
        out.push_str(&rest[..i]);
        let after = &rest[i + 2..];
        let known = after.find("}}").and_then(|j| {
            let name = after[..j].trim();
            let value = vars.iter().rev().find(|(k, _)| k == name)?;
            is_ident(name).then_some((j, &value.1))
        });
        match known {
            Some((j, v)) => {
                out.push_str(v);
                rest = &after[j + 2..];
            }
            None => {
                out.push_str("{{");
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| x.to_string()).collect()
    }
    fn task(args: &[(&str, Option<&str>)]) -> Task {
        Task {
            name: "deploy".into(),
            args: args
                .iter()
                .map(|(n, d)| ArgSpec {
                    name: n.to_string(),
                    default: d.map(str::to_string),
                })
                .collect(),
            ..Default::default()
        }
    }
    fn pairs(v: &[(&str, &str)]) -> Vec<(String, String)> {
        v.iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect()
    }

    #[test]
    fn positional_named_and_rest() {
        let t = task(&[("target", None), ("tag", Some("latest"))]);
        let b = bind_args(&t, &s(&["staging"])).unwrap();
        assert_eq!(b.named, pairs(&[("target", "staging"), ("tag", "latest")]));
        assert!(b.rest.is_empty());
        let b = bind_args(&t, &s(&["tag=v2", "prod", "extra", "--", "--tag=x"])).unwrap();
        assert_eq!(b.named, pairs(&[("target", "prod"), ("tag", "v2")]));
        assert_eq!(b.rest, s(&["extra", "--tag=x"]));
        let b = bind_args(&t, &s(&["--target=qa", "--verbose"])).unwrap();
        assert_eq!(b.named, pairs(&[("target", "qa"), ("tag", "latest")]));
        assert_eq!(b.rest, s(&["--verbose"]));
    }

    #[test]
    fn missing_argument_shows_usage() {
        let t = task(&[("target", None), ("tag", Some("latest"))]);
        let e = bind_args(&t, &[]).unwrap_err().to_string();
        assert!(
            e.contains("needs the argument 'target'")
                && e.contains("fsr run deploy <target> [tag=latest]"),
            "{e}"
        );
    }

    #[test]
    fn tasks_without_args_get_everything() {
        let b = bind_args(&task(&[]), &s(&["a", "--", "b=1"])).unwrap();
        assert_eq!(b.rest, s(&["a", "--", "b=1"]));
    }

    #[test]
    fn templating_only_touches_known_names() {
        let v = pairs(&[("APP", "web"), ("PORT", "1"), ("PORT", "3000")]);
        assert_eq!(
            template("run {{APP}} on {{ PORT }} {{.Names}} {{NOPE}} {{", &v),
            "run web on 3000 {{.Names}} {{NOPE}} {{"
        );
        assert_eq!(template("no vars", &v), "no vars");
    }

    #[test]
    fn dotenv_profile_overrides_base() {
        let d = tempfile::tempdir().unwrap();
        std::fs::write(
            d.path().join(".env"),
            "# c\nA=1\nexport B=\"two words\"\nbad line\n",
        )
        .unwrap();
        std::fs::write(d.path().join(".env.staging"), "A=9\nC='x'\n").unwrap();
        assert_eq!(
            load_dotenv(d.path(), None),
            pairs(&[("A", "1"), ("B", "two words")])
        );
        assert_eq!(
            load_dotenv(d.path(), Some("staging")),
            pairs(&[("A", "9"), ("B", "two words"), ("C", "x")])
        );
        assert!(load_dotenv(&d.path().join("none"), None).is_empty());
    }
}
