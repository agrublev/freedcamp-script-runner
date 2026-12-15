//! The bottom of the frame: shortcut bar, status line and command footer.

use super::{ellipsize, pad, put, width};
use crate::ui::theme::{Role, Theme};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;

/// One `[key] Label` pair of the shortcut bar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shortcut {
    pub key: String,
    pub label: String,
}

impl Shortcut {
    /// A pair shown as `[key] label`.
    pub fn new(key: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            label: label.into(),
        }
    }

    /// Display width of `[key] label`.
    pub fn width(&self) -> usize {
        width(&self.key) + 3 + width(&self.label)
    }
}

/// Gap between two pairs.
const GAP: usize = 2;

/// Lay `items` out over at most `rows` rows of `w` columns: indices per row.
/// Pairs fill a row left to right; the first pair that fits on no remaining
/// row is dropped together with every pair after it (never clipped).
pub fn layout_shortcuts(items: &[Shortcut], w: usize, rows: usize) -> Vec<Vec<usize>> {
    let mut out: Vec<Vec<usize>> = Vec::new();
    let mut used = 0;
    for (i, it) in items.iter().enumerate() {
        let iw = it.width();
        let fits_here = out
            .last()
            .is_some_and(|r| !r.is_empty() && used + GAP + iw <= w);
        if fits_here {
            used += GAP + iw;
            if let Some(r) = out.last_mut() {
                r.push(i);
            }
        } else if out.len() < rows && iw <= w {
            out.push(vec![i]);
            used = iw;
        } else {
            break;
        }
    }
    out
}

/// Draw the shortcut bar into `rect` (interior rows; padded here): key in
/// accent, label in body. Returns how many pairs are shown.
pub fn draw_shortcut_bar(buf: &mut Buffer, rect: Rect, items: &[Shortcut], theme: Theme) -> usize {
    let c = pad(rect);
    let lay = layout_shortcuts(items, c.width as usize, c.height as usize);
    for (r, row) in lay.iter().enumerate() {
        let y = c.y + r as u16;
        let mut x = c.x;
        for (n, &i) in row.iter().enumerate() {
            if n > 0 {
                x += GAP as u16;
            }
            let it = &items[i];
            let key = format!("[{}]", it.key);
            x = put(buf, x, y, &key, width(&key), theme.fg(Role::Accent));
            x = put(buf, x, y, " ", 1, theme.fg(Role::Body));
            x = put(buf, x, y, &it.label, width(&it.label), theme.fg(Role::Body));
        }
    }
    lay.iter().map(Vec::len).sum()
}

/// Colour of a status message.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Severity {
    /// Body colour (welcome line, plain feedback).
    #[default]
    Info,
    /// Green (`✓ Copied …`).
    Ok,
    /// Amber (hints such as an unassigned shortcut).
    Warn,
    /// Red (errors).
    Err,
}

impl Severity {
    fn role(self) -> Role {
        match self {
            Severity::Info => Role::Body,
            Severity::Ok => Role::Ok,
            Severity::Warn => Role::Warn,
            Severity::Err => Role::Err,
        }
    }
}

/// One status-line message: `• HH:MM:SS  text`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct StatusMsg {
    /// Already formatted, e.g. `12:18:19` (tests pass a fixed time).
    pub time: String,
    pub text: String,
    pub severity: Severity,
}

impl StatusMsg {
    /// A message stamped with the current local time.
    pub fn now(text: impl Into<String>, severity: Severity) -> Self {
        Self {
            time: chrono::Local::now().format("%H:%M:%S").to_string(),
            text: text.into(),
            severity,
        }
    }
}

/// Draw the status line into the first row of `rect` (padded here).
pub fn draw_status_line(buf: &mut Buffer, rect: Rect, msg: &StatusMsg, theme: Theme) {
    let c = pad(rect);
    if c.height == 0 || c.width == 0 {
        return;
    }
    let end = c.right();
    let mut x = put(buf, c.x, c.y, "• ", 2, theme.fg(Role::Accent));
    x = put(
        buf,
        x,
        c.y,
        &msg.time,
        end.saturating_sub(x) as usize,
        theme.fg(Role::Muted),
    );
    let left = end.saturating_sub(x + 2) as usize;
    if left > 0 {
        let text = ellipsize(&msg.text, left);
        put(buf, x + 2, c.y, &text, left, theme.fg(msg.severity.role()));
    }
}

/// Draw the 2-row command footer: `⌘ LABEL  [y] Copy`, then `$ command`.
pub fn draw_command_footer(buf: &mut Buffer, rect: Rect, label: &str, command: &str, theme: Theme) {
    draw_command_footer_with(buf, rect, label, command, true, theme);
}

/// The footer with the `[y] Copy` hint only when `copy_hint` (search modes
/// type `y` into the query instead of copying).
pub fn draw_command_footer_with(
    buf: &mut Buffer,
    rect: Rect,
    label: &str,
    command: &str,
    copy_hint: bool,
    theme: Theme,
) {
    let c = pad(rect);
    if c.height == 0 || c.width == 0 {
        return;
    }
    let end = c.right();
    let head = ellipsize(&format!("⌘ {label}"), c.width as usize);
    let mut x = put(
        buf,
        c.x,
        c.y,
        &head,
        c.width as usize,
        theme.bold(Role::Accent),
    );
    if copy_hint && x + 2 + 8 <= end {
        x = put(buf, x + 2, c.y, "[y]", 3, theme.fg(Role::Accent));
        put(buf, x, c.y, " Copy", 5, theme.fg(Role::Muted));
    }
    if c.height < 2 {
        return;
    }
    let y = c.y + 1;
    let x = put(buf, c.x, y, "$ ", c.width as usize, theme.fg(Role::Accent));
    let left = end.saturating_sub(x) as usize;
    put(
        buf,
        x,
        y,
        &ellipsize(command, left),
        left,
        theme.fg(Role::Text),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bar() -> Vec<Shortcut> {
        [
            ("Enter", "Run"),
            ("/", "Search"),
            ("1-7", "Group"),
            ("←→", "Pane"),
            ("y", "Copy cmd"),
            ("?", "Help"),
            ("q", "Quit"),
        ]
        .iter()
        .map(|(k, l)| Shortcut::new(*k, *l))
        .collect()
    }

    #[test]
    fn widths() {
        assert_eq!(Shortcut::new("Enter", "Run").width(), 11);
        assert_eq!(Shortcut::new("←→", "Pane").width(), 9);
    }

    #[test]
    fn one_row_when_it_fits() {
        let lay = layout_shortcuts(&bar(), 96, 2);
        assert_eq!(lay, [vec![0, 1, 2, 3, 4, 5, 6]]);
    }

    #[test]
    fn wraps_then_drops_whole_pairs_from_the_right() {
        // 11+2+10+2+11 = 36 fits; "[←→] Pane" (9) would need 47
        let lay = layout_shortcuts(&bar(), 40, 2);
        assert_eq!(lay, [vec![0, 1, 2], vec![3, 4, 5]]);
        let lay = layout_shortcuts(&bar(), 40, 1);
        assert_eq!(lay, [vec![0, 1, 2]]);
        assert!(layout_shortcuts(&bar(), 5, 2).is_empty());
        assert!(layout_shortcuts(&bar(), 80, 0).is_empty());
    }
}
