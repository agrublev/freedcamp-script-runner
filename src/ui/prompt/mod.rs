//! Full-screen question screens in the dashboard look (PROMPTS-SPEC §1):
//! [`select`], [`confirm`], [`text`], [`secret`] and [`multi`]. Each screen is
//! a pure state machine implementing [`Picker`](super::Picker) (testable with
//! `TestBackend`), run through [`ui::run`](super::run) so the terminal guard,
//! signals and back navigation keep working. A finished prompt prints one
//! receipt line to stderr ([`receipt`]); a cancelled one prints nothing.
//!
//! `None` from a prompt function means cancelled: [`App::back`] makes Esc
//! report [`Cancel::Back`](super::nav::Cancel) (the bar says `[Esc] Back`),
//! otherwise Esc reports `Cancel::Quit` and the call site prints its cancel
//! line. `q` / Ctrl+C on a screen that cannot go back, and any signal, are a
//! hard stop: the prompt functions return the [`Quit`] error ([`outcome`])
//! so no command goes on writing files after the user quit, and `main`
//! exits non-zero (1, or `128 + sig`).

mod app;
mod confirm;
mod multi;
pub mod receipt;
mod screen;
mod select;
mod text;
mod text_spec;

pub use app::App;
pub use confirm::{Confirm, ConfirmScreen};
pub use multi::MultiScreen;
pub use screen::{Geo, geo};
pub use select::{Choice, SelectScreen, label_col};
pub use text::TextScreen;
pub use text_spec::Text;

use receipt::Answer;
use std::io::IsTerminal;
use zeroize::Zeroizing;

/// The error a prompt returns when it was quit with `q`, Ctrl+C or a
/// signal (not Esc): the command stops where it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Quit;

impl std::fmt::Display for Quit {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("cancelled")
    }
}

impl std::error::Error for Quit {}

/// Whether `e` is (or wraps) a [`Quit`].
pub fn is_quit(e: &anyhow::Error) -> bool {
    e.downcast_ref::<Quit>().is_some()
}

/// A screen's answer, or the [`Quit`] error when it was quit with `q` /
/// Ctrl+C (`quit_key`) on a screen that cannot go back to the menu, or by
/// a signal (`signal` != 0). Esc stays `Ok(None)`, and so does `q` on a
/// screen opened from the menu (`back`: nothing has changed yet, and the
/// command prints its cancel line and exits 0 like the dashboards do).
pub fn outcome<T>(
    out: Option<T>,
    quit_key: bool,
    back: bool,
    signal: usize,
) -> anyhow::Result<Option<T>> {
    if out.is_none() && ((quit_key && !back) || signal != 0) {
        return Err(Quit.into());
    }
    Ok(out)
}

/// Whether stdin and stdout are both terminals (prompts need both).
pub fn is_interactive() -> bool {
    std::io::stdin().is_terminal() && std::io::stdout().is_terminal()
}

/// The error a prompt returns without a terminal: names the question and
/// the app's [`App::no_tty`] hint (the flag / argument / env var to use).
pub fn no_terminal_error(app: &App, question: &str) -> anyhow::Error {
    let hint = if app.no_tty.is_empty() {
        String::new()
    } else {
        format!(" {}", app.no_tty)
    };
    anyhow::anyhow!("\"{question}\" needs an interactive terminal (stdin and stdout).{hint}")
}

fn ensure_tty(app: &App, question: &str) -> anyhow::Result<()> {
    if is_interactive() {
        Ok(())
    } else {
        Err(no_terminal_error(app, question))
    }
}

/// Ask one question with `choices`; `default` is preselected. Returns the
/// chosen index, `None` when cancelled.
pub fn select(
    app: &App,
    question: &str,
    choices: Vec<Choice>,
    default: usize,
) -> anyhow::Result<Option<usize>> {
    ensure_tty(app, question)?;
    let mut screen = SelectScreen::new(app.clone(), question, choices, default);
    let labels: Vec<String> = screen.choices().iter().map(|c| c.label.clone()).collect();
    let out = super::run_mut(&mut screen)?;
    let out = outcome(out, screen.quit_pressed(), app.back, super::interrupted())?;
    if let Some(i) = out {
        let label = labels.get(i).map_or("", String::as_str);
        receipt::print(app.theme, question, &receipt::answer(Answer::Choice(label)));
    }
    Ok(out)
}

/// Ask a yes/no question. `Some(answer)`, or `None` when cancelled (with
/// [`Confirm::esc_no`], Esc answers `Some(false)` instead).
pub fn confirm(app: &App, c: Confirm) -> anyhow::Result<Option<bool>> {
    ensure_tty(app, &c.question)?;
    let question = c.question.clone();
    let mut screen = ConfirmScreen::new(app.clone(), c);
    let out = super::run_mut(&mut screen)?;
    let out = outcome(out, screen.quit_pressed(), app.back, super::interrupted())?;
    if let Some(yes) = out {
        receipt::print(app.theme, &question, &receipt::answer(Answer::YesNo(yes)));
    }
    Ok(out)
}

/// Ask for a line of text. `None` when cancelled (with [`Text::esc_skip`],
/// Esc answers `Some("")` instead).
pub fn text(app: &App, t: Text) -> anyhow::Result<Option<String>> {
    ensure_tty(app, &t.question)?;
    let question = t.question.clone();
    let mut screen = TextScreen::new(app.clone(), t);
    let out = super::run_mut(&mut screen)?;
    let out = outcome(out, screen.quit_pressed(), app.back, super::interrupted())?;
    let out = out.map(|v| v.as_str().to_string());
    if let Some(v) = &out {
        receipt::print(app.theme, &question, &receipt::answer(Answer::Text(v)));
    }
    Ok(out)
}

/// Ask for a secret: drawn as bullets, never echoed, never in the receipt.
/// An empty answer is rejected. `None` when cancelled.
pub fn secret(app: &App, question: &str, help: &str) -> anyhow::Result<Option<Zeroizing<String>>> {
    ensure_tty(app, question)?;
    let mut screen = TextScreen::secret(app.clone(), question, help);
    let out = super::run_mut(&mut screen)?;
    let out = outcome(out, screen.quit_pressed(), app.back, super::interrupted())?;
    if let Some(v) = &out {
        receipt::print(app.theme, question, &receipt::answer(Answer::Secret(v)));
    }
    Ok(out)
}

/// Check any number of `items` (`preselected` start checked). Returns the
/// checked indexes in order (possibly empty), `None` when cancelled.
pub fn multi(
    app: &App,
    question: &str,
    items: Vec<String>,
    preselected: &[usize],
) -> anyhow::Result<Option<Vec<usize>>> {
    ensure_tty(app, question)?;
    let total = items.len();
    let mut screen = MultiScreen::new(app.clone(), question, items, preselected);
    let out = super::run_mut(&mut screen)?;
    let out = outcome(out, screen.quit_pressed(), app.back, super::interrupted())?;
    if let Some(v) = &out {
        let a = Answer::Checked { n: v.len(), total };
        receipt::print(app.theme, question, &receipt::answer(a));
    }
    Ok(out)
}
