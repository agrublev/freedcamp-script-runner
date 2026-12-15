//! Drawing helpers shared by the alexa-style screens (SPEC §2): the rounded
//! frame, rules, two-pane split, header, pane titles, band rows, shortcut bar,
//! status line, command footer, scroll markers and the small-terminal screen.
//!
//! Every helper takes a [`Theme`], clips with `unicode-width` and never panics
//! at any size: all writes go through [`put`], which ignores cells outside the
//! buffer.

mod bar;
mod frame;
mod layout;
mod rows;

pub use bar::{
    Severity, Shortcut, StatusMsg, draw_command_footer, draw_command_footer_with,
    draw_shortcut_bar, draw_status_line, layout_shortcuts,
};
pub use frame::{Joint, draw_divider, draw_frame, draw_rule, draw_skeleton};
pub use layout::{Layout, LayoutSpec, Panes, left_pane_width, split_panes};
pub use rows::{
    Header, ScrollView, Status, draw_band, draw_header, draw_pane_rule, draw_pane_title,
    draw_scroll_marker, flatten_band, scroll_view,
};

use crate::ui::theme::{Role, Theme};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Style;
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

/// Smallest size that gets the full chrome; below it [`draw_too_small`].
pub const MIN_W: u16 = 30;
/// See [`MIN_W`].
pub const MIN_H: u16 = 8;
/// Width of the left pane between its borders (before clamping).
pub const LEFT_PANE_W: u16 = 29;

/// Whether `area` is below the minimum chrome size.
pub fn too_small(area: Rect) -> bool {
    area.width < MIN_W || area.height < MIN_H
}

/// Write `s` at (x, y), at most `max` columns and never past the buffer edge.
/// Returns the x after the last written cell. Out-of-buffer writes are no-ops.
pub fn put(buf: &mut Buffer, x: u16, y: u16, s: &str, max: usize, st: Style) -> u16 {
    let a = buf.area;
    if x < a.left() || x >= a.right() || y < a.top() || y >= a.bottom() || max == 0 {
        return x;
    }
    buf.set_stringn(x, y, s, max, st).0
}

/// `rect` without its 1-column padding on each side.
pub fn pad(rect: Rect) -> Rect {
    Rect::new(
        rect.x.saturating_add(1),
        rect.y,
        rect.width.saturating_sub(2),
        rect.height,
    )
}

/// Display width of `s`.
pub fn width(s: &str) -> usize {
    UnicodeWidthStr::width(s)
}

/// `s` clipped to `max` columns, ending in `…` when it had to be cut.
pub fn ellipsize(s: &str, max: usize) -> String {
    if width(s) <= max {
        return s.to_string();
    }
    if max == 0 {
        return String::new();
    }
    let mut out = String::new();
    let mut w = 0;
    for c in s.chars() {
        let cw = c.width().unwrap_or(0);
        if w + cw > max - 1 {
            break;
        }
        w += cw;
        out.push(c);
    }
    out.push('…');
    out
}

/// Draw `text` centred horizontally and vertically in `rect` (ellipsized).
pub fn draw_centered(buf: &mut Buffer, rect: Rect, text: &str, st: Style) {
    if rect.width == 0 || rect.height == 0 {
        return;
    }
    let t = ellipsize(text, rect.width as usize);
    let x = rect.x + (rect.width.saturating_sub(width(&t) as u16)) / 2;
    let y = rect.y + rect.height.saturating_sub(1) / 2;
    put(buf, x, y, &t, rect.width as usize, st);
}

/// Clear `area` and draw a centred amber `terminal too small`.
pub fn draw_too_small(buf: &mut Buffer, area: Rect, theme: Theme) {
    let area = area.intersection(buf.area);
    buf.set_style(area, Style::reset());
    for y in area.top()..area.bottom() {
        for x in area.left()..area.right() {
            if let Some(c) = buf.cell_mut((x, y)) {
                c.reset();
            }
        }
    }
    draw_centered(buf, area, "terminal too small", theme.fg(Role::Warn));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::theme::ColorLevel;

    #[test]
    fn ellipsize_clips_by_display_width() {
        assert_eq!(ellipsize("hello", 5), "hello");
        assert_eq!(ellipsize("hello", 4), "hel…");
        assert_eq!(ellipsize("hello", 1), "…");
        assert_eq!(ellipsize("hello", 0), "");
        assert_eq!(ellipsize("🔨🔨🔨", 4), "🔨…");
        assert_eq!(ellipsize("🔨🔨🔨", 5), "🔨🔨…");
    }

    #[test]
    fn put_ignores_out_of_bounds() {
        let mut b = Buffer::empty(Rect::new(0, 0, 3, 1));
        assert_eq!(put(&mut b, 5, 0, "x", 9, Style::new()), 5);
        assert_eq!(put(&mut b, 0, 3, "x", 9, Style::new()), 0);
        put(&mut b, 1, 0, "abcdef", 99, Style::new());
        assert_eq!(b[(2, 0)].symbol(), "b");
        // a wide char that does not fit in the last cell is skipped
        put(&mut b, 2, 0, "🔨", 9, Style::new());
        assert_eq!(b[(2, 0)].symbol(), "b");
    }

    #[test]
    fn too_small_screen_at_tiny_sizes() {
        let t = Theme::new(ColorLevel::TrueColor);
        for (w, h) in [(1, 1), (2, 1), (5, 3), (29, 8), (30, 7)] {
            let a = Rect::new(0, 0, w, h);
            assert!(too_small(a));
            let mut b = Buffer::empty(a);
            draw_too_small(&mut b, a, t);
        }
        let a = Rect::new(0, 0, 25, 5);
        let mut b = Buffer::empty(a);
        draw_too_small(&mut b, a, t);
        let row: String = (0..25).map(|x| b[(x, 2)].symbol().to_string()).collect();
        assert_eq!(row.trim(), "terminal too small");
        assert!(!too_small(Rect::new(0, 0, 30, 8)));
    }
}
