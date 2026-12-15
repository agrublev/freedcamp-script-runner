//! The one line a finished prompt leaves in the scrollback (stderr):
//! `✓ Which direction? · encrypt`. A cancelled prompt prints none; a secret
//! is always shown as [`HIDDEN`].

use crate::ui::theme::{Role, Theme};
use ratatui::style::Color;

/// What a secret's receipt shows instead of the value.
pub const HIDDEN: &str = "(hidden)";

/// A finished prompt's answer, per prompt kind.
#[derive(Clone, Copy)]
pub enum Answer<'a> {
    /// The chosen label of a select.
    Choice(&'a str),
    /// A confirm's answer.
    YesNo(bool),
    /// A text answer (empty shows `(empty)`).
    Text(&'a str),
    /// A secret: the value is never shown, only [`HIDDEN`].
    Secret(&'a str),
    /// How many of `total` a multi-select checked.
    Checked { n: usize, total: usize },
}

impl std::fmt::Debug for Answer<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Answer::Secret(_) => f.write_str("Secret(..)"),
            other => f.write_str(&answer(*other)),
        }
    }
}

/// The text a receipt shows for `a` (never a secret's value or length).
pub fn answer(a: Answer) -> String {
    match a {
        Answer::Choice(l) => l.to_string(),
        Answer::YesNo(y) => if y { "Yes" } else { "No" }.to_string(),
        Answer::Text("") => "(empty)".to_string(),
        Answer::Text(t) => t.to_string(),
        Answer::Secret(_) => HIDDEN.to_string(),
        Answer::Checked { n, total } => format!("{n} of {total}"),
    }
}

/// The receipt without colour.
pub fn line(question: &str, answer: &str) -> String {
    format!("✓ {question} · {answer}")
}

/// The receipt coloured with `theme` (plain when it has no colour).
pub fn styled(theme: Theme, question: &str, answer: &str) -> String {
    if !theme.has_color() {
        return line(question, answer);
    }
    let c = |r: Role| theme.color(r).map(sgr).unwrap_or_default();
    format!(
        "{}✓\x1b[0m {}{question}\x1b[0m {}·\x1b[0m {}\x1b[1m{answer}\x1b[0m",
        c(Role::Ok),
        c(Role::Body),
        c(Role::Muted),
        c(Role::Text),
    )
}

/// Print the receipt to stderr.
pub fn print(theme: Theme, question: &str, answer: &str) {
    eprintln!("{}", styled(theme, question, answer));
}

/// The SGR sequence that sets `color` as the foreground.
fn sgr(color: Color) -> String {
    let named = |n: u8| format!("\x1b[{n}m");
    match color {
        Color::Rgb(r, g, b) => format!("\x1b[38;2;{r};{g};{b}m"),
        Color::Indexed(i) => format!("\x1b[38;5;{i}m"),
        Color::Black => named(30),
        Color::Red => named(31),
        Color::Green => named(32),
        Color::Yellow => named(33),
        Color::Blue => named(34),
        Color::Magenta => named(35),
        Color::Cyan => named(36),
        Color::Gray => named(37),
        Color::DarkGray => named(90),
        Color::LightRed => named(91),
        Color::LightGreen => named(92),
        Color::LightYellow => named(93),
        Color::LightBlue => named(94),
        Color::LightMagenta => named(95),
        Color::LightCyan => named(96),
        Color::White => named(97),
        Color::Reset => named(39),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::theme::ColorLevel;

    #[test]
    fn answers_per_kind() {
        assert_eq!(answer(Answer::Choice("encrypt")), "encrypt");
        assert_eq!(answer(Answer::YesNo(true)), "Yes");
        assert_eq!(answer(Answer::YesNo(false)), "No");
        assert_eq!(answer(Answer::Text("")), "(empty)");
        assert_eq!(answer(Answer::Text("feat/x")), "feat/x");
        assert_eq!(answer(Answer::Checked { n: 2, total: 5 }), "2 of 5");
        for v in ["FAKE-KEY-123", "", "•••"] {
            assert_eq!(answer(Answer::Secret(v)), HIDDEN);
            assert!(!format!("{:?}", Answer::Secret(v)).contains("FAKE"));
        }
    }

    #[test]
    fn plain_and_coloured() {
        assert_eq!(line("Add git tag?", "No"), "✓ Add git tag? · No");
        let none = Theme::new(ColorLevel::None);
        assert_eq!(styled(none, "Q", "A"), "✓ Q · A");
        for l in [
            ColorLevel::Ansi16,
            ColorLevel::Ansi256,
            ColorLevel::TrueColor,
        ] {
            let s = styled(Theme::new(l), "Q", "A");
            assert!(s.contains("\x1b[") && s.contains('Q') && s.contains('A'));
        }
    }
}
