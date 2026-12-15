//! What every prompt screen shares: the state around the question (app,
//! status line, cancel kind), the geometry and the chrome around the body
//! (frame, header, question title, shortcut bar, status line, footer).

use super::App;
use crate::ui::chrome::{self, Header, Layout, LayoutSpec, Severity, StatusMsg, ellipsize, pad};
use crate::ui::dashboard::{KeyHelp, bar_of};
use crate::ui::nav::Cancel;
use crate::ui::theme::{ColorLevel, Role, Theme};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::text::{Line, Span};

/// State shared by every prompt screen.
#[derive(Debug, Clone)]
pub(crate) struct Base {
    pub app: App,
    pub status: StatusMsg,
    pub cancel: Cancel,
    /// Ended by `q` / Ctrl+C (not Esc): the command must stop.
    pub quit_key: bool,
    /// Area of the last render / handle (drives `screen_id`).
    pub area: Rect,
}

impl Base {
    pub fn new(app: App, welcome: &str) -> Self {
        let status = StatusMsg {
            time: (app.clock)(),
            text: welcome.into(),
            severity: Severity::Info,
        };
        Self {
            app,
            status,
            cancel: Cancel::Quit,
            quit_key: false,
            area: Rect::default(),
        }
    }

    pub fn theme(&self) -> Theme {
        self.app.theme
    }

    /// Replace the status-line message.
    pub fn say(&mut self, text: impl Into<String>, severity: Severity) {
        self.status = StatusMsg {
            time: (self.app.clock)(),
            text: text.into(),
            severity,
        };
    }

    /// End the screen cancelled with `q` / Ctrl+C.
    pub fn quit<T>(&mut self) -> Option<Option<T>> {
        self.cancel = Cancel::Quit;
        self.quit_key = true;
        Some(None)
    }

    /// End the screen cancelled with Esc: back to the menu when the app
    /// allows it, else a plain cancel.
    pub fn esc<T>(&mut self) -> Option<Option<T>> {
        self.cancel = if self.app.back {
            Cancel::Back
        } else {
            Cancel::Quit
        };
        Some(None)
    }

    /// The Esc row of a key table; `answer` overrides the label when Esc
    /// answers the question (`No`, `Skip`) instead of cancelling.
    pub fn esc_key(&self, answer: Option<&str>) -> KeyHelp {
        match answer {
            Some(a) => key("Esc", a, &format!("Answer \"{a}\"")),
            None if self.app.back => key("Esc", "Back", "Back to the menu"),
            None => key("Esc", &self.app.esc, "Cancel"),
        }
    }

    pub fn screen_id(&self) -> u64 {
        u64::from(chrome::too_small(self.area)) * 99
    }

    /// Amber hint for a key that does nothing here.
    pub fn no_shortcut(&mut self, c: char) {
        self.say(
            format!("No shortcut for \"{c}\" — see the keys below"),
            Severity::Warn,
        );
    }
}

/// One key-table row.
pub(crate) fn key(k: &str, bar: &str, help: &str) -> KeyHelp {
    KeyHelp {
        key: k.into(),
        bar: bar.into(),
        help: help.into(),
    }
}

/// Where a prompt screen draws.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Geo {
    pub layout: Layout,
    /// The question title row (height 0 or 1).
    pub title: Rect,
    /// Rows under the title rule that repeat the whole question in its own
    /// case when the upper-case title row clips it (height 0 when it fits).
    pub question: Rect,
    /// Rows under the title rule and the question rows (interior, no padding).
    pub body: Rect,
}

/// Most rows the full question may take when the title row clips it.
const QUESTION_ROWS: usize = 3;

/// Width of the title row's marker (`! ` / `▸ `) plus the question and
/// its suffix.
fn title_width(title: &Title) -> usize {
    2 + chrome::width(&title.question.to_uppercase()) + 1 + chrome::width(&title.suffix)
}

/// The geometry of a prompt screen at `area` (same regions as the
/// dashboards: header, body, shortcut bar, status line, command footer).
/// The bar gets a second row only when `keys` need it at this width. When
/// `title` does not fit its row, up to 3 body rows (leaving the body at
/// least 2) repeat the whole question, wrapped.
pub fn geo(area: Rect, keys: &[KeyHelp], title: &Title) -> Geo {
    let w = area.width.saturating_sub(4) as usize;
    let rows = chrome::layout_shortcuts(&bar_of(keys), w, 2).len().max(1) as u16;
    // prompts have no detail strip to protect: the status line and header
    // rows 2-3 come back once the body keeps 5 content rows
    let spec = LayoutSpec {
        shortcut_rows: rows,
        detail_reserve: 2,
        ..LayoutSpec::default()
    };
    let layout = Layout::compute(area, &spec);
    let b = layout.body;
    let head = 2.min(b.height);
    let rest = Rect::new(b.x, b.y + head, b.width, b.height - head);
    let inner = pad(rest).width as usize;
    let q = if title_width(title) > inner {
        let room = (rest.height as usize).saturating_sub(2).min(QUESTION_ROWS);
        wrap_clip(title.question, inner, room).len() as u16
    } else {
        0
    };
    Geo {
        title: Rect::new(b.x, b.y, b.width, b.height.min(1)),
        question: Rect::new(rest.x, rest.y, rest.width, q),
        body: Rect::new(rest.x, rest.y + q, rest.width, rest.height - q),
        layout,
    }
}

/// The question title above the body.
pub struct Title<'a> {
    pub question: &'a str,
    /// Muted text after the question (`[1-2 / Enter]`, `2/5 selected`).
    pub suffix: String,
    /// Red question with an amber `!` marker.
    pub danger: bool,
}

/// Draw the chrome; `None` (after drawing "terminal too small") when the
/// area is below the minimum.
pub(crate) fn draw(
    buf: &mut Buffer,
    area: Rect,
    base: &Base,
    title: &Title,
    keys: &[KeyHelp],
    command: &str,
) -> Option<Geo> {
    let t = base.theme();
    if chrome::too_small(area) {
        chrome::draw_too_small(buf, area, t);
        return None;
    }
    let g = geo(area, keys, title);
    chrome::draw_skeleton(buf, &g.layout, false, t);
    chrome::draw_header(buf, g.layout.header, &header(&base.app), t);
    draw_title(buf, g.title, title, t);
    if g.body.y > g.title.y + 1 {
        let r = Rect::new(g.title.x, g.title.y + 1, g.title.width, 1);
        chrome::draw_pane_rule(buf, r, t);
    }
    let q = pad(g.question);
    let lines = wrap_clip(title.question, q.width as usize, q.height as usize);
    for (i, l) in lines.iter().enumerate() {
        chrome::put(
            buf,
            q.x,
            q.y + i as u16,
            l,
            q.width as usize,
            t.fg(Role::Text),
        );
    }
    chrome::draw_shortcut_bar(buf, g.layout.shortcuts, &bar_of(keys), t);
    if let Some(s) = g.layout.status {
        chrome::draw_status_line(buf, s, &base.status, t);
    }
    if let Some(f) = g.layout.footer {
        chrome::draw_command_footer_with(buf, f, "COMMAND", command, false, t);
    }
    Some(g)
}

fn header(app: &App) -> Header {
    let t = app.theme;
    let third = if app.tip.is_empty() {
        Line::default()
    } else {
        Line::from(vec![
            Span::styled("Tip: ", t.fg(Role::Muted)),
            Span::styled(app.tip.clone(), t.fg(Role::Body)),
        ])
    };
    let title = if app.icon.is_empty() {
        app.title.clone()
    } else {
        format!("{} {}", app.icon, app.title)
    };
    Header {
        title,
        version: app.version.clone(),
        status: chrome::Status {
            ok: true,
            text: app.status.clone(),
        },
        project: app.project.clone(),
        path: app.path.clone(),
        third,
    }
}

fn draw_title(buf: &mut Buffer, row: Rect, title: &Title, t: Theme) {
    let c = pad(row);
    if c.height == 0 || c.width == 0 {
        return;
    }
    let mut parts: Vec<(String, Style)> = Vec::new();
    if title.danger {
        parts.push(("! ".into(), t.bold(Role::Warn)));
    } else if t.level == ColorLevel::None {
        parts.push(("▸ ".into(), Style::new()));
    }
    let q_style = t.bold(if title.danger {
        Role::Err
    } else {
        Role::Accent
    });
    parts.push((title.question.to_uppercase(), q_style));
    if !title.suffix.is_empty() {
        parts.push((format!(" {}", title.suffix), t.fg(Role::Muted)));
    }
    // the suffix (`[y / n]`, `[1-2 / Enter]` …) keeps its room: the
    // question is cut first
    let suffix = if title.suffix.is_empty() {
        None
    } else {
        parts.pop()
    };
    let keep = suffix.as_ref().map_or(0, |(s, _)| chrome::width(s));
    let total = c.width as usize;
    let mut x = c.x;
    for (s, st) in parts {
        let left = c.right().saturating_sub(x) as usize;
        let room = if keep < total {
            left.saturating_sub(keep)
        } else {
            left
        };
        if room == 0 {
            break;
        }
        let shown = ellipsize(&s, room);
        x = chrome::put(buf, x, c.y, &shown, room, st);
    }
    if let Some((s, st)) = suffix {
        let left = c.right().saturating_sub(x) as usize;
        if left > 0 {
            chrome::put(buf, x, c.y, &ellipsize(&s, left), left, st);
        }
    }
}

/// `text` (newlines kept) wrapped to `w` columns, at most `max` rows; a cut
/// last row ends in `…`.
pub(crate) fn wrap_clip(text: &str, w: usize, max: usize) -> Vec<String> {
    if text.trim().is_empty() || w == 0 || max == 0 {
        return Vec::new();
    }
    let mut v = crate::ui::wrap(text, w);
    if v.len() > max {
        v.truncate(max);
        if let Some(last) = v.last_mut() {
            *last = ellipsize(&format!("{last} …"), w);
        }
    }
    v
}

/// Pointer, its style and the label style of a list row.
pub(crate) fn pointer(selected: bool, t: Theme) -> (&'static str, Style, Style) {
    if selected {
        ("▸ ", t.fg(Role::Accent), t.bold(Role::Text))
    } else {
        ("  ", Style::new(), t.fg(Role::Body))
    }
}

/// `▸ ` + band on the selected row (call [`chrome::flatten_band`] after the
/// row's text).
pub(crate) fn band(buf: &mut Buffer, row: Rect, selected: bool, t: Theme) {
    if selected {
        chrome::draw_band(buf, row, t);
    }
}

/// Lines of a detail block scrolled to `off` in `h` rows: (first line,
/// rows of lines shown, `↑` marker, `↓` marker). Markers need 3+ rows.
pub(crate) fn detail_view(total: usize, h: usize, off: usize) -> (usize, usize, bool, bool) {
    if total <= h {
        return (0, total, false, false);
    }
    if h < 3 {
        return (off.min(total - h), h, false, false);
    }
    let off = off.min(max_detail_off(total, h));
    let up = off > 0;
    let avail = h - usize::from(up);
    if off + avail >= total {
        (off, total - off, up, false)
    } else {
        (off, avail - 1, up, true)
    }
}

/// The largest useful scroll offset of a detail block.
pub(crate) fn max_detail_off(total: usize, h: usize) -> usize {
    match h {
        _ if total <= h => 0,
        0..=2 => total - h,
        _ => total - (h - 1),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detail_view_markers_fit() {
        for total in 0..20 {
            for h in 0..8 {
                for off in 0..25 {
                    let (s, rows, up, down) = detail_view(total, h, off);
                    assert!(rows + usize::from(up) + usize::from(down) <= h.max(rows));
                    assert!(s + rows <= total);
                    if total <= h {
                        assert_eq!((s, rows), (0, total));
                    }
                }
            }
        }
        assert_eq!(detail_view(10, 5, 0), (0, 4, false, true));
        assert_eq!(detail_view(10, 5, 99), (6, 4, true, false));
        assert_eq!(detail_view(10, 5, 2), (2, 3, true, true));
    }

    #[test]
    fn geo_has_title_rule_and_body() {
        let t = Title {
            question: "Short?",
            suffix: "[y / n]".into(),
            danger: false,
        };
        let g = geo(Rect::new(0, 0, 80, 24), &[], &t);
        assert_eq!(g.question.height, 0);
        assert_eq!(g.title.y, g.layout.body.y);
        assert_eq!(g.body.y, g.title.y + 2);
        assert_eq!(g.body.bottom(), g.layout.body.bottom());
    }
}
