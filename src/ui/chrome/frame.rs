//! The outer rounded frame, full-width rules, the two-pane joints and divider.

use super::layout::{Layout, split_panes};
use super::put;
use crate::ui::theme::{Role, Theme};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;

/// A joint where the pane divider meets a horizontal line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Joint {
    /// `┬`: the divider starts below.
    Down,
    /// `┴`: the divider ends above.
    Up,
    /// `┼`: the divider crosses.
    Cross,
}

impl Joint {
    fn glyph(self) -> &'static str {
        match self {
            Joint::Down => "┬",
            Joint::Up => "┴",
            Joint::Cross => "┼",
        }
    }
}

fn hline(buf: &mut Buffer, area: Rect, y: u16, ends: (&str, &str), theme: Theme) {
    if area.width == 0 {
        return;
    }
    let st = theme.fg(Role::Border);
    let inner = area.width.saturating_sub(2) as usize;
    put(buf, area.x, y, ends.0, 1, st);
    put(buf, area.x + 1, y, &"─".repeat(inner), inner, st);
    if area.width > 1 {
        put(buf, area.right() - 1, y, ends.1, 1, st);
    }
}

/// Draw the rounded border around `area` and clear its interior.
/// Returns the interior (between the border cells).
pub fn draw_frame(buf: &mut Buffer, area: Rect, theme: Theme) -> Rect {
    let area = area.intersection(buf.area);
    for y in area.top()..area.bottom() {
        for x in area.left()..area.right() {
            if let Some(c) = buf.cell_mut((x, y)) {
                c.reset();
            }
        }
    }
    if area.height == 0 {
        return area;
    }
    hline(buf, area, area.y, ("╭", "╮"), theme);
    if area.height > 1 {
        hline(buf, area, area.bottom() - 1, ("╰", "╯"), theme);
    }
    let st = theme.fg(Role::Border);
    for y in area.y + 1..area.bottom().saturating_sub(1) {
        put(buf, area.x, y, "│", 1, st);
        if area.width > 1 {
            put(buf, area.right() - 1, y, "│", 1, st);
        }
    }
    Rect::new(
        area.x.saturating_add(1),
        area.y.saturating_add(1),
        area.width.saturating_sub(2),
        area.height.saturating_sub(2),
    )
}

/// A full-width `├────┤` rule across the frame `area` at row `y`.
pub fn draw_rule(buf: &mut Buffer, area: Rect, y: u16, theme: Theme) {
    hline(buf, area, y, ("├", "┤"), theme);
}

/// Put a joint glyph on an already drawn horizontal line (rule or border),
/// only strictly inside the frame's corners.
fn draw_joint(buf: &mut Buffer, area: Rect, y: u16, x: u16, j: Joint, theme: Theme) {
    if x > area.x && x + 1 < area.right() {
        put(buf, x, y, j.glyph(), 1, theme.fg(Role::Border));
    }
}

/// A vertical `│` pane divider at column `x` for rows `y..y+h`.
pub fn draw_divider(buf: &mut Buffer, x: u16, y: u16, h: u16, theme: Theme) {
    for r in y..y.saturating_add(h) {
        put(buf, x, r, "│", 1, theme.fg(Role::Border));
    }
}

/// Draw the frame, every rule of `layout`, and (when `two_panes`) the pane
/// divider with `┬`/`┴` joints where it meets the rule or border above and
/// below the body.
pub fn draw_skeleton(buf: &mut Buffer, layout: &Layout, two_panes: bool, theme: Theme) {
    let area = layout.area;
    draw_frame(buf, area, theme);
    if area.height < 2 {
        return;
    }
    for &y in &layout.rules {
        draw_rule(buf, area, y, theme);
    }
    if !two_panes || layout.body.height == 0 {
        return;
    }
    let p = split_panes(layout.body, area.width);
    if p.divider_x + 1 >= area.right() || p.left.width == 0 {
        return;
    }
    draw_divider(buf, p.divider_x, layout.body.y, layout.body.height, theme);
    draw_joint(
        buf,
        area,
        layout.above_body(),
        p.divider_x,
        Joint::Down,
        theme,
    );
    draw_joint(
        buf,
        area,
        layout.below_body(),
        p.divider_x,
        Joint::Up,
        theme,
    );
}
