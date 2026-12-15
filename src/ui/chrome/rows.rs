//! Row helpers: header, pane titles and rules, the selection band, scroll
//! markers and the scroll window that makes room for them.

use super::{ellipsize, pad, put, width};
use crate::ui::theme::{ColorLevel, Role, Theme};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Style};
use ratatui::text::Line;

/// The status dot of the header: green `●` + text when ok, red otherwise.
/// An empty `text` hides the dot too.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Status {
    pub ok: bool,
    pub text: String,
}

/// The 3-row header: title/version + status, project row, third row.
#[derive(Debug, Clone, Default)]
pub struct Header {
    /// Shown upper-case after `◉ `.
    pub title: String,
    /// Shown as ` · v<version>`; empty hides it.
    pub version: String,
    pub status: Status,
    /// Project folder name (row 2).
    pub project: String,
    /// Project path, home already shortened to `~` (row 2, dim).
    pub path: String,
    /// Row 3, pre-styled by the caller (`Last run: …` or a tip).
    pub third: Line<'static>,
}

/// Draw styled segments left to right from `x`, within `max` columns.
fn segs(buf: &mut Buffer, x: u16, y: u16, max: u16, parts: &[(&str, Style)]) -> u16 {
    let end = x.saturating_add(max);
    let mut cx = x;
    for (s, st) in parts {
        if cx >= end {
            break;
        }
        cx = put(buf, cx, y, s, (end - cx) as usize, *st);
    }
    cx - x
}

fn header_row1(buf: &mut Buffer, r: Rect, h: &Header, t: Theme) {
    let version = if h.version.is_empty() {
        String::new()
    } else {
        format!(" · v{}", h.version)
    };
    let title = format!("◉ {}", h.title.to_uppercase());
    let right_text = format!("● {}", h.status.text);
    let lw = width(&title) + width(&version);
    let rw = width(&right_text);
    if !h.status.text.is_empty() && lw + 2 + rw <= r.width as usize {
        let dot = t.fg(if h.status.ok { Role::Ok } else { Role::Err });
        let rx = r.right() - rw as u16;
        segs(
            buf,
            rx,
            r.y,
            rw as u16,
            &[("● ", dot), (&h.status.text, t.fg(Role::Body))],
        );
    }
    let title = ellipsize(&title, r.width as usize);
    let parts = [
        (title.as_str(), t.bold(Role::Accent)),
        (&version, t.fg(Role::Muted)),
    ];
    segs(buf, r.x, r.y, r.width, &parts);
}

fn header_row2(buf: &mut Buffer, r: Rect, h: &Header, t: Theme) {
    let used = segs(
        buf,
        r.x,
        r.y,
        r.width,
        &[
            ("Project: ", t.fg(Role::Muted)),
            ("◉ ", t.fg(Role::Accent)),
            (&h.project, t.bold(Role::Text)),
        ],
    );
    let left = (r.width - used) as usize;
    if left > 2 && !h.path.is_empty() {
        let path = ellipsize(&h.path, left - 2);
        put(buf, r.x + used + 2, r.y, &path, left - 2, t.fg(Role::Muted));
    }
}

/// Draw up to `rect.height` header rows into `rect` (interior rows; the
/// 1-column padding is applied here). Callers drop rows by passing a shorter
/// rect.
pub fn draw_header(buf: &mut Buffer, rect: Rect, h: &Header, theme: Theme) {
    let c = pad(rect);
    if c.width == 0 {
        return;
    }
    let row = |i: u16| Rect::new(c.x, c.y + i, c.width, 1);
    if c.height >= 1 {
        header_row1(buf, row(0), h, theme);
    }
    if c.height >= 2 {
        header_row2(buf, row(1), h, theme);
    }
    if c.height >= 3 {
        let parts: Vec<(&str, Style)> = h
            .third
            .spans
            .iter()
            .map(|s| {
                (
                    s.content.as_ref(),
                    theme.apply(h.third.style.patch(s.style)),
                )
            })
            .collect();
        segs(buf, c.x, c.y + 2, c.width, &parts);
    }
}

/// A pane title row: bold accent when focused (with a `▸ ` prefix when the
/// theme has no colour), body colour otherwise.
pub fn draw_pane_title(buf: &mut Buffer, rect: Rect, title: &str, focused: bool, theme: Theme) {
    let c = pad(rect);
    let st = if focused {
        theme.bold(Role::Accent)
    } else {
        theme.fg(Role::Body)
    };
    let text = if focused && theme.level == ColorLevel::None {
        format!("▸ {title}")
    } else {
        title.to_string()
    };
    put(
        buf,
        c.x,
        c.y,
        &ellipsize(&text, c.width as usize),
        c.width as usize,
        st,
    );
}

/// The `─` rule under a pane title, padded like the content.
pub fn draw_pane_rule(buf: &mut Buffer, rect: Rect, theme: Theme) {
    let c = pad(rect);
    let w = c.width as usize;
    put(buf, c.x, c.y, &"─".repeat(w), w, theme.fg(Role::Border));
}

/// Paint the selected-row style (band or REVERSED) across the padded row.
/// Draw the row's text after this so it keeps the background.
pub fn draw_band(buf: &mut Buffer, rect: Rect, theme: Theme) {
    let c = pad(Rect::new(rect.x, rect.y, rect.width, rect.height.min(1)));
    buf.set_style(c, theme.selected());
}

/// At 16 colours and without colour the selection is REVERSED: a cell that
/// keeps its own foreground would show as a differently coloured block.
/// Reset every colour on the selected row so it is one solid bar (BOLD and
/// REVERSED stay). A no-op at 256 colours and truecolor (the band is a bg).
pub fn flatten_band(buf: &mut Buffer, rect: Rect, theme: Theme) {
    if matches!(theme.level, ColorLevel::Ansi256 | ColorLevel::TrueColor) {
        return;
    }
    let c = pad(Rect::new(rect.x, rect.y, rect.width, rect.height.min(1))).intersection(buf.area);
    for y in c.top()..c.bottom() {
        for x in c.left()..c.right() {
            if let Some(cell) = buf.cell_mut((x, y)) {
                cell.fg = Color::Reset;
                cell.bg = Color::Reset;
            }
        }
    }
}

/// A muted `↑ n more` / `↓ n more` row.
pub fn draw_scroll_marker(buf: &mut Buffer, rect: Rect, up: bool, n: usize, theme: Theme) {
    let c = pad(rect);
    let text = format!("{} {n} more", if up { "↑" } else { "↓" });
    put(
        buf,
        c.x,
        c.y,
        &ellipsize(&text, c.width as usize),
        c.width as usize,
        theme.fg(Role::Muted),
    );
}

/// Which items of a scrolled list are on screen. Rows on screen: the `↑`
/// marker when [`ScrollView::up`], then `rows` items from `offset`, then the
/// `↓` marker when [`ScrollView::down`]. Lists under 3 rows get no markers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScrollView {
    pub offset: usize,
    pub rows: usize,
    /// Items hidden above / below the window.
    pub above: usize,
    pub below: usize,
    /// Whether marker rows are drawn (height ≥ 3).
    pub markers: bool,
}

impl ScrollView {
    /// Whether the `↑ n more` row is shown.
    pub fn up(&self) -> bool {
        self.markers && self.above > 0
    }
    /// Whether the `↓ n more` row is shown.
    pub fn down(&self) -> bool {
        self.markers && self.below > 0
    }
}

/// Item rows available from `off` in `height` rows (markers need 3+ rows).
fn rows_from(off: usize, total: usize, height: usize) -> usize {
    if total <= height || height < 3 {
        return height.min(total.saturating_sub(off));
    }
    let avail = height - usize::from(off > 0);
    if off + avail >= total {
        total - off
    } else {
        avail - 1
    }
}

/// Scroll window over `total` items in `height` rows that keeps `selected`
/// visible, starting from the previous `offset`.
pub fn scroll_view(selected: usize, total: usize, height: usize, offset: usize) -> ScrollView {
    if total <= height || height == 0 {
        let rows = total.min(height);
        return ScrollView {
            offset: 0,
            rows,
            above: 0,
            below: total - rows,
            markers: false,
        };
    }
    let sel = selected.min(total - 1);
    let mut off = offset.min(sel);
    while off < sel && sel >= off + rows_from(off, total, height) {
        off += 1;
    }
    // no blank rows below the last item
    let max_off = if height < 3 {
        total - height
    } else {
        total - (height - 1)
    };
    off = off.min(max_off);
    let rows = rows_from(off, total, height);
    ScrollView {
        offset: off,
        rows,
        above: off,
        below: total - off - rows,
        markers: height >= 3,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scroll_view_fits_everything() {
        assert_eq!(
            scroll_view(2, 5, 10, 0),
            ScrollView {
                offset: 0,
                rows: 5,
                above: 0,
                below: 0,
                markers: false
            }
        );
        assert_eq!(scroll_view(0, 0, 10, 3).rows, 0);
        assert_eq!(scroll_view(0, 5, 0, 0).rows, 0);
    }

    #[test]
    fn scroll_view_keeps_selection_and_markers_in_height() {
        for total in 1..30 {
            for height in 1..12 {
                let mut off = 0;
                for sel in (0..total).chain((0..total).rev()) {
                    let v = scroll_view(sel, total, height, off);
                    off = v.offset;
                    let used = v.rows + usize::from(v.up()) + usize::from(v.down());
                    assert!(used <= height, "t={total} h={height} s={sel} {v:?}");
                    assert!(
                        sel >= v.offset && sel < v.offset + v.rows,
                        "t={total} h={height} s={sel} {v:?}"
                    );
                    assert_eq!(v.above + v.rows + v.below, total);
                    assert_eq!(v.above, v.offset);
                }
            }
        }
    }

    #[test]
    fn scroll_view_at_end_shows_top_marker_only() {
        let v = scroll_view(19, 20, 5, 0);
        assert_eq!(
            v,
            ScrollView {
                offset: 16,
                rows: 4,
                above: 16,
                below: 0,
                markers: true
            }
        );
        let v = scroll_view(0, 20, 5, 16);
        assert_eq!(
            v,
            ScrollView {
                offset: 0,
                rows: 4,
                above: 0,
                below: 16,
                markers: true
            }
        );
    }
}
