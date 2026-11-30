//! Port of `lib/running/parseTask.js`: split a task's script into its inline
//! `KEY=value` prefix, the program and the rest.
use crate::parse::{Task, is_ident};

#[derive(Debug, Clone, PartialEq)]
pub struct Script {
    pub lang: Option<String>,
    /// Ordered env overlay (profile vars first, then inline `KEY=value`).
    pub env: Vec<(String, String)>,
    /// Executable (`node` for javascript tasks).
    pub kind: String,
    /// Remaining argument string (or full JS source for javascript tasks).
    pub full: String,
}

fn set(env: &mut Vec<(String, String)>, k: &str, v: &str) {
    if let Some(e) = env.iter_mut().find(|(ek, _)| ek == k) {
        e.1 = v.into();
    } else {
        env.push((k.into(), v.into()));
    }
}

/// A leading `KEY=value` word fsr can set itself. Quotes, `$` and backticks
/// need the shell, so those words stay in the script.
fn inline_env(word: &str) -> Option<(&str, &str)> {
    let (k, v) = word.split_once('=')?;
    (is_ident(k) && !v.contains(['"', '\'', '$', '`', '(', '\\'])).then_some((k, v))
}

pub fn is_javascript(lang: Option<&str>) -> bool {
    matches!(
        lang.map(str::to_ascii_lowercase).as_deref(),
        Some("javascript" | "js" | "node" | "mjs")
    )
}

pub fn parse_task(t: &Task) -> Script {
    let mut env = Vec::new();
    if let Some(p) = &t.env {
        set(&mut env, "NODE_ENV", p);
        set(&mut env, "FSR_ENV", p);
    }
    if is_javascript(t.lang.as_deref()) {
        return Script {
            lang: t.lang.clone(),
            env,
            kind: "node".into(),
            full: t.script.clone(),
        };
    }
    // Only the first line can carry a `KEY=value` prefix: a later `X=1` line
    // is the script's own business.
    let (first, rest) = match t.script.split_once('\n') {
        Some((f, r)) => (f, Some(r)),
        None => (t.script.as_str(), None),
    };
    let mut words: Vec<&str> = first.split(' ').collect();
    let mut i = 0;
    while i < words.len()
        && let Some((k, v)) = inline_env(words[i])
    {
        set(&mut env, k, v);
        i += 1;
    }
    words.drain(..i);
    let kind = if words.is_empty() {
        String::new()
    } else {
        words.remove(0).to_string()
    };
    let mut full = words.join(" ");
    if let Some(r) = rest {
        full.push('\n');
        full.push_str(r);
    }
    Script {
        lang: t.lang.clone(),
        env,
        kind,
        full,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn task(script: &str, lang: &str, env: Option<&str>) -> Task {
        Task {
            script: script.into(),
            lang: Some(lang.into()),
            env: env.map(Into::into),
            ..Default::default()
        }
    }
    #[test]
    fn splits_env_and_command() {
        let s = parse_task(&task("A=1 B=x=y yarn build --prod", "bash", None));
        assert_eq!(
            s.env,
            vec![("A".into(), "1".into()), ("B".into(), "x=y".into())]
        );
        assert_eq!(s.kind, "yarn");
        assert_eq!(s.full, "build --prod");
    }
    #[test]
    fn profile_env_and_override() {
        let s = parse_task(&task("NODE_ENV=test jest", "bash", Some("staging")));
        assert_eq!(s.env[0], ("NODE_ENV".into(), "test".into()));
        assert_eq!(s.env[1], ("FSR_ENV".into(), "staging".into()));
    }
    #[test]
    fn javascript_verbatim() {
        let s = parse_task(&task("console.log(1 + 1)", "javascript", None));
        assert_eq!(s.kind, "node");
        assert_eq!(s.full, "console.log(1 + 1)");
    }
    #[test]
    fn only_the_first_line_carries_env() {
        let s = parse_task(&task("pwd\nX=1\necho hi", "bash", None));
        assert!(s.env.is_empty(), "{:?}", s.env);
        assert_eq!(
            (s.kind.as_str(), s.full.as_str()),
            ("pwd", "\nX=1\necho hi")
        );
        let s = parse_task(&task("X=1 echo a\nY=2 echo b", "bash", None));
        assert_eq!(s.env, vec![("X".into(), "1".into())]);
        assert_eq!(
            (s.kind.as_str(), s.full.as_str()),
            ("echo", "a\nY=2 echo b")
        );
    }
    #[test]
    fn quoted_values_stay_with_the_shell() {
        let s = parse_task(&task("MSG=\"hello world\" echo $MSG", "bash", None));
        assert!(s.env.is_empty());
        assert_eq!(s.kind, "MSG=\"hello");
        let s = parse_task(&task("a=b=c --x=1 run", "bash", None));
        assert_eq!(s.env, vec![("a".into(), "b=c".into())]);
        assert_eq!(s.kind, "--x=1");
    }
}
