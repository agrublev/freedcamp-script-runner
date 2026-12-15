//! The ratatui pickers: the two-pane [`dashboard`] (bare `fsr` menu, `fsr
//! start`) and the search list ([`autocomplete`]), drawn with [`chrome`] and
//! coloured by [`theme`]. Each picker is a pure state machine (`handle(Input)`) plus a
//! `render(area, buf)` so it can be snapshot-tested with `TestBackend`.

pub mod autocomplete;
pub mod chrome;
pub mod clipboard;
pub mod dashboard;
pub mod fuzzy;
pub mod menu;
pub mod nav;
pub mod prompt;
pub mod task_picker;
pub mod theme;

use ratatui::buffer::Buffer;
use ratatui::crossterm::event::{
    self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers, MouseButton, MouseEventKind,
};
use ratatui::layout::Rect;
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

/// Picker input, decoupled from crossterm so state logic is testable.
#[derive(Debug, Clone, PartialEq)]
pub enum Input {
    Char(char),
    Up,
    Down,
    Left,
    Right,
    PageUp,
    PageDown,
    Home,
    End,
    Enter,
    Tab,
    Backspace,
    Esc,
    CtrlC,
    /// Ctrl+U: clear the query.
    CtrlU,
    /// Primary-button press at a 0-based terminal cell.
    Click {
        col: u16,
        row: u16,
    },
    ScrollUp,
    ScrollDown,
    Resize,
    Other,
}

pub fn from_event(ev: Event) -> Input {
    match ev {
        Event::Key(KeyEvent {
            code,
            modifiers,
            kind,
            ..
        }) if kind != KeyEventKind::Release => {
            let ctrl = modifiers.contains(KeyModifiers::CONTROL);
            let alt = modifiers.contains(KeyModifiers::ALT);
            match code {
                KeyCode::Char('c') if ctrl => Input::CtrlC,
                KeyCode::Char('u') if ctrl => Input::CtrlU,
                KeyCode::Char(c) if !ctrl && !alt && !c.is_control() => Input::Char(c),
                KeyCode::Up => Input::Up,
                KeyCode::Down => Input::Down,
                KeyCode::Left => Input::Left,
                KeyCode::Right => Input::Right,
                KeyCode::PageUp => Input::PageUp,
                KeyCode::PageDown => Input::PageDown,
                KeyCode::Home => Input::Home,
                KeyCode::End => Input::End,
                KeyCode::Enter => Input::Enter,
                KeyCode::Tab => Input::Tab,
                KeyCode::Backspace | KeyCode::Delete => Input::Backspace,
                KeyCode::Esc => Input::Esc,
                _ => Input::Other,
            }
        }
        Event::Mouse(m) => match m.kind {
            MouseEventKind::Down(MouseButton::Left) => Input::Click {
                col: m.column,
                row: m.row,
            },
            MouseEventKind::ScrollUp => Input::ScrollUp,
            MouseEventKind::ScrollDown => Input::ScrollDown,
            _ => Input::Other,
        },
        Event::Paste(_) => Input::Other,
        Event::Resize(..) => Input::Resize,
        _ => Input::Other,
    }
}

/// A picker that can be driven by [`run`].
pub trait Picker {
    type Out;
    /// `Some(result)` ends the picker (`result` may be `None` = cancelled).
    fn handle(&mut self, input: Input, area: Rect) -> Option<Option<Self::Out>>;
    fn render(&mut self, area: Rect, buf: &mut Buffer);
    /// Changes whenever the picker switches to a different screen; the event
    /// loop then fully repaints instead of diffing against the old screen.
    fn screen_id(&self) -> u64 {
        0
    }
    /// How the picker was cancelled when `handle` returned `Some(None)`.
    fn cancel(&self) -> nav::Cancel {
        nav::Cancel::Quit
    }
}

/// Restores the terminal even on early return / panic.
struct Guard;
impl Drop for Guard {
    fn drop(&mut self) {
        let _ = ratatui::crossterm::execute!(
            std::io::stdout(),
            ratatui::crossterm::event::DisableMouseCapture,
            // ratatui::restore() does not re-show the cursor draw() hid; the
            // Terminal's Drop does, but be explicit in case it is leaked.
            ratatui::crossterm::cursor::Show
        );
        ratatui::restore();
    }
}

/// Run a picker like ink does: inline in the normal screen at full terminal
/// height (no alternate screen), raw mode + mouse reporting. On exit the last
/// frame stays visible and the cursor moves below it, as with ink.
pub fn run<P: Picker>(mut p: P) -> anyhow::Result<Option<P::Out>> {
    run_mut(&mut p)
}

/// [`run`] on a borrowed picker, so the caller can ask it afterwards how it
/// ended (prompt screens tell Esc from `q` / Ctrl+C this way).
pub fn run_mut<P: Picker>(p: &mut P) -> anyhow::Result<Option<P::Out>> {
    use ratatui::{TerminalOptions, Viewport};
    let (cols, rows) = ratatui::crossterm::terminal::size().unwrap_or((80, 24));
    // Scroll existing output up like ink does, then draw a fixed full-height
    // viewport (avoids the cursor-position query Viewport::Inline needs).
    if !NO_PADDING.swap(false, std::sync::atomic::Ordering::SeqCst) {
        print!("{}", "\n".repeat(rows as usize));
        let _ = std::io::Write::flush(&mut std::io::stdout());
    }
    // crossterm drops colours when NO_COLOR is set, even when FSR_COLOR asked
    // for some (SPEC §4): make its output follow the theme's decision.
    ratatui::crossterm::style::force_color_output(theme::Theme::detect().has_color());
    // installs a panic hook that restores the terminal
    let mut term = ratatui::init_with_options(TerminalOptions {
        viewport: Viewport::Fixed(Rect::new(0, 0, cols, rows)),
    });
    let _g = Guard;
    ratatui::crossterm::execute!(
        std::io::stdout(),
        ratatui::crossterm::event::EnableMouseCapture
    )?;
    // A new Terminal assumes a blank screen and only writes changed cells, so
    // anything already on screen (a previous picker, shell output) showed
    // through wherever the new frame has spaces. Force a full erase + redraw.
    reset_viewport(&mut term)?;
    let res = event_loop(p, &mut term);
    if let Ok(None) = res {
        // A signal always quits; otherwise the picker says how it was left.
        nav::cancelled(if interrupted() != 0 {
            nav::Cancel::Quit
        } else {
            p.cancel()
        });
    }
    // Erase the picker so the next screen / task output starts clean.
    let _ = reset_viewport(&mut term);
    let _ = term.set_cursor_position((0, 0));
    let _ = term.show_cursor();
    drop(_g);
    res
}

/// Erase the whole viewport and invalidate ratatui's diff buffers so the next
/// draw repaints every cell (used on start, screen transitions and exit).
/// `Terminal::clear` is avoided: it queries the cursor position, which can time
/// out; `resize` on a fixed viewport erases it and resets the buffers instead.
pub fn reset_viewport<B: ratatui::backend::Backend>(
    term: &mut ratatui::Terminal<B>,
) -> Result<(), B::Error> {
    let area = term.get_frame().area();
    term.resize(area)
}

/// The flag that fsr's signal handlers set (see `runner::install_signal_flag`).
static SIGNALS: std::sync::OnceLock<std::sync::Arc<std::sync::atomic::AtomicUsize>> =
    std::sync::OnceLock::new();
/// The signal that ended a picker (0 = none).
static INTERRUPTED: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
/// Set when the next picker redraws over the previous one (back navigation).
static NO_PADDING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Let pickers end when fsr receives SIGINT / SIGTERM / SIGHUP. Those
/// handlers only set `flag`; without this a picker would ignore the signal
/// and keep running after its terminal is gone.
pub fn watch_signals(flag: std::sync::Arc<std::sync::atomic::AtomicUsize>) {
    let _ = SIGNALS.set(flag);
}

/// The signal number that ended a picker, or 0.
pub fn interrupted() -> usize {
    INTERRUPTED.load(std::sync::atomic::Ordering::SeqCst)
}

/// The next picker replaces the one just closed (Esc back to the menu): it
/// must not push another screen of blank lines into the scrollback.
pub fn skip_next_padding() {
    NO_PADDING.store(true, std::sync::atomic::Ordering::SeqCst);
}

/// The next terminal event, or `None` when a watched signal arrived. Polls so
/// a signal is noticed within a fraction of a second.
fn next_event() -> anyhow::Result<Option<Event>> {
    use std::sync::atomic::Ordering::SeqCst;
    loop {
        let sig = SIGNALS.get().map_or(0, |f| f.load(SeqCst));
        if sig != 0 {
            INTERRUPTED.store(sig, SeqCst);
            return Ok(None);
        }
        if event::poll(std::time::Duration::from_millis(200))? {
            return Ok(Some(event::read()?));
        }
    }
}

fn event_loop<P: Picker>(
    p: &mut P,
    term: &mut ratatui::DefaultTerminal,
) -> anyhow::Result<Option<P::Out>> {
    let mut shown = p.screen_id();
    loop {
        if p.screen_id() != shown {
            shown = p.screen_id();
            reset_viewport(term)?;
        }
        term.draw(|f| {
            let a = f.area();
            p.render(a, f.buffer_mut());
        })?;
        let Some(ev) = next_event()? else {
            return Ok(None);
        };
        let input = from_event(ev);
        if input == Input::Resize {
            let (w, h) = ratatui::crossterm::terminal::size()?;
            term.resize(Rect::new(0, 0, w, h))?;
        }
        let area = term.get_frame().area();
        if let Some(out) = p.handle(input, area) {
            return Ok(out);
        }
    }
}

/// `fsrLog.log` from lib/utils/console.js: gray `HH:MM:SS [LOG] msg`.
pub fn log(msg: &str) {
    println!(
        "\x1b[90m{}\x1b[39m \x1b[90;1m[LOG]\x1b[0m {msg}",
        chrono::Local::now().format("%H:%M:%S")
    );
}

// ---------- text helpers ----------

/// Display width in terminal columns.
pub fn width(s: &str) -> usize {
    UnicodeWidthStr::width(s)
}

/// Truncate to display width.
pub fn clip(s: &str, max: usize) -> String {
    let mut w = 0;
    let mut out = String::new();
    for c in s.chars() {
        let cw = c.width().unwrap_or(0);
        if w + cw > max {
            break;
        }
        w += cw;
        out.push(c);
    }
    out
}

/// Greedy word wrap (like wrap-ansi used by ink), hard-breaking long words.
pub fn wrap(s: &str, max: usize) -> Vec<String> {
    let max = max.max(1);
    let mut lines = Vec::new();
    for para in s.split('\n') {
        let mut cur = String::new();
        for word in para.split(' ').filter(|w| !w.is_empty()) {
            let mut word = word.to_string();
            loop {
                let sep = usize::from(!cur.is_empty());
                if width(&cur) + sep + width(&word) <= max {
                    if sep == 1 {
                        cur.push(' ');
                    }
                    cur.push_str(&word);
                    break;
                }
                if !cur.is_empty() {
                    lines.push(std::mem::take(&mut cur));
                    continue;
                }
                let head = clip(&word, max);
                word = word[head.len()..].to_string();
                lines.push(head);
                if word.is_empty() {
                    break;
                }
            }
        }
        lines.push(cur);
    }
    while lines.len() > 1 && lines.last().is_some_and(String::is_empty) {
        lines.pop();
    }
    lines
}

/// moment().calendar() for a past/future timestamp in ms.
pub fn calendar(ms: f64, now: chrono::DateTime<chrono::Local>) -> String {
    use chrono::{Datelike, TimeZone};
    let Some(t) = chrono::Local.timestamp_millis_opt(ms as i64).single() else {
        return String::new();
    };
    let days = (t.date_naive() - now.date_naive()).num_days();
    let time = t.format("%-I:%M %p").to_string();
    match days {
        0 => format!("Today at {time}"),
        -1 => format!("Yesterday at {time}"),
        1 => format!("Tomorrow at {time}"),
        -6..=-2 => format!("Last {} at {time}", t.format("%A")),
        2..=6 => format!("{} at {time}", t.format("%A")),
        _ => format!("{:02}/{:02}/{}", t.month(), t.day(), t.year()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn wrap_breaks_words() {
        assert_eq!(wrap("aa bb cc", 5), ["aa bb", "cc"]);
        assert_eq!(wrap("abcdefgh", 3), ["abc", "def", "gh"]);
    }
    #[test]
    fn moment_calendar() {
        use chrono::TimeZone;
        let now = chrono::Local
            .with_ymd_and_hms(2026, 10, 25, 22, 44, 0)
            .unwrap();
        let ms = |d: chrono::DateTime<chrono::Local>| d.timestamp_millis() as f64;
        assert_eq!(calendar(ms(now), now), "Today at 10:44 PM");
        assert_eq!(
            calendar(
                ms(chrono::Local
                    .with_ymd_and_hms(2026, 10, 24, 9, 5, 0)
                    .unwrap()),
                now
            ),
            "Yesterday at 9:05 AM"
        );
        assert_eq!(
            calendar(
                ms(chrono::Local
                    .with_ymd_and_hms(2026, 10, 20, 9, 5, 0)
                    .unwrap()),
                now
            ),
            "Last Tuesday at 9:05 AM"
        );
        assert_eq!(
            calendar(
                ms(chrono::Local.with_ymd_and_hms(2026, 1, 2, 9, 5, 0).unwrap()),
                now
            ),
            "01/02/2026"
        );
    }
}
