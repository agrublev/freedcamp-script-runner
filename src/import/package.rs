//! package.json scripts → tasks, grouped by what they do, each with a
//! description that says more than the command itself.

use super::{Imported, ImportedTask};
use anyhow::{Context, Result};

/// (group, sentence) for a script name such as `test` or `build:prod`.
fn known(base: &str) -> Option<(&'static str, &'static str)> {
    Some(match base {
        "start" => ("Development", "Starts the app"),
        "dev" | "serve" | "server" => ("Development", "Starts the development server"),
        "watch" => ("Development", "Rebuilds when files change"),
        "preview" => ("Development", "Serves the production build locally"),
        "storybook" => ("Development", "Starts Storybook"),
        "build" | "compile" | "bundle" => ("Build", "Builds the project"),
        "clean" => ("Build", "Removes build output"),
        "docs" => ("Build", "Builds the documentation"),
        "test" | "tests" => ("Test", "Runs the tests"),
        "e2e" => ("Test", "Runs the end-to-end tests"),
        "coverage" => ("Test", "Runs the tests and reports coverage"),
        "lint" | "eslint" => ("Quality", "Checks the code with the linter"),
        "format" | "fmt" | "prettier" => ("Quality", "Formats the code"),
        "typecheck" | "type-check" | "types" | "tsc" => ("Quality", "Checks the types"),
        "check" | "validate" | "verify" => ("Quality", "Runs the project's checks"),
        "release" => ("Release", "Cuts a release"),
        "publish" => ("Release", "Publishes the package"),
        "deploy" => ("Release", "Deploys the project"),
        "version" | "bump" => ("Release", "Changes the version number"),
        "prepare" | "prepublishOnly" | "prepack" | "postinstall" | "preinstall" | "install" => {
            ("Lifecycle", "Runs by itself during install or publish")
        }
        _ => return None,
    })
}

/// Group and description for one script.
pub fn describe(name: &str, cmd: &str) -> (&'static str, String) {
    let (base, variant) = match name.split_once([':', '-', '.']) {
        Some((b, v)) if known(b).is_some() => (b, Some(v)),
        _ => (name, None),
    };
    let runs = format!("Runs `{}`.", cmd.trim());
    match known(base) {
        Some((group, sentence)) => {
            let variant = variant
                .map(|v| format!(" ({})", v.replace([':', '-', '.'], " ")))
                .unwrap_or_default();
            (group, format!("{sentence}{variant}. {runs}"))
        }
        None => ("Scripts", runs),
    }
}

/// Scripts as (name, command), in file order.
pub fn scripts(text: &str) -> Result<Vec<(String, String)>> {
    let pkg: serde_json::Value = serde_json::from_str(text).context("parsing package.json")?;
    Ok(pkg["scripts"]
        .as_object()
        .map(|m| {
            m.iter()
                .map(|(k, v)| (k.clone(), v.as_str().unwrap_or("").to_string()))
                .collect()
        })
        .unwrap_or_default())
}

pub fn from_scripts(scripts: &[(String, String)]) -> Imported {
    let mut out = Imported::default();
    for (name, cmd) in scripts {
        if cmd.trim().is_empty() {
            continue;
        }
        let (group, description) = describe(name, cmd);
        out.push(
            group,
            ImportedTask {
                name: name.clone(),
                description,
                lang: "bash".into(),
                script: cmd.clone(),
                ..Default::default()
            },
        );
    }
    out
}

pub fn import(text: &str) -> Result<Imported> {
    Ok(from_scripts(&scripts(text)?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn descriptions_say_what_the_script_is_for() {
        assert_eq!(
            describe("build", "tsc -p ."),
            ("Build", "Builds the project. Runs `tsc -p .`.".to_string())
        );
        assert_eq!(
            describe("test:unit", "vitest run tests/unit"),
            (
                "Test",
                "Runs the tests (unit). Runs `vitest run tests/unit`.".to_string()
            )
        );
        assert_eq!(
            describe("find-scripts", "echo hi"),
            ("Scripts", "Runs `echo hi`.".to_string())
        );
    }

    #[test]
    fn groups_keep_file_order_and_skip_empty_scripts() {
        let i = import(
            r#"{"scripts":{"test":"vitest","build":"tsc","test:watch":"vitest --watch","noop":""}}"#,
        )
        .unwrap();
        let groups: Vec<(&str, Vec<&str>)> = i
            .groups
            .iter()
            .map(|(g, t)| (g.as_str(), t.iter().map(|t| t.name.as_str()).collect()))
            .collect();
        assert_eq!(
            groups,
            vec![
                ("Test", vec!["test", "test:watch"]),
                ("Build", vec!["build"])
            ]
        );
        assert!(import("{}").unwrap().groups.is_empty());
        assert!(import("not json").is_err());
    }
}
