//! Where every part of the dashboard goes for a given area and mode. The
//! renderer and the mouse handler both use [`Geo`], so a click always lands
//! on what was drawn there.

use super::model::Mode;
use crate::ui::chrome::{self, Layout, LayoutSpec};
use ratatui::layout::Rect;

/// Below this width the two panes collapse into one column.
pub const COMPACT_W: u16 = 82;

/// A list region: its title row and the rows under the title rule.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Pane {
    /// Title row (height 0 or 1); the `─` rule is the row below it.
    pub title: Rect,
    /// List rows (interior: no padding).
    pub list: Rect,
}

impl Pane {
    /// A pane over `r`: title row, rule row, then `list` rows.
    fn over(r: Rect, head_rows: u16) -> Self {
        let head = head_rows.min(r.height);
        Self {
            title: Rect::new(r.x, r.y, r.width, r.height.min(1)),
            list: Rect::new(r.x, r.y + head, r.width, r.height - head),
        }
    }
}

/// Every region of one rendered screen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Geo {
    pub layout: Layout,
    /// Single-column layout (width below [`COMPACT_W`]).
    pub compact: bool,
    /// Left pane (two-pane dashboard only).
    pub left: Option<Pane>,
    /// Entries pane, compact column, search results or help text.
    pub main: Pane,
    /// Search mode: the `NAME GROUP SUMMARY` header row, when there is room.
    pub columns: Option<Rect>,
    /// Detail strip (its `─` rule is the first row), when there is room.
    pub detail: Option<Rect>,
}

/// Whether `area` gets the single-column layout.
pub fn is_compact(area: Rect) -> bool {
    area.width < COMPACT_W
}

/// Compute the geometry. `detail_rows` is the strip height wanted under the
/// entries (rule included; 0 = none); it shrinks so at least 3 list rows stay.
pub fn compute(area: Rect, mode: Mode, detail_rows: u16) -> Geo {
    let layout = Layout::compute(area, &LayoutSpec::default());
    let compact = is_compact(area);
    let body = layout.body;
    let mut g = Geo {
        layout,
        compact,
        left: None,
        main: Pane::over(body, 2),
        columns: None,
        detail: None,
    };
    match mode {
        Mode::Help => {}
        Mode::Search => {
            if body.height >= 6 {
                g.columns = Some(Rect::new(body.x, body.y + 1, body.width, 1));
                g.main = Pane::over(body, 3);
            }
        }
        Mode::Dashboard => {
            let right = if compact {
                body
            } else {
                let p = chrome::split_panes(body, area.width);
                g.left = Some(Pane::over(p.left, 2));
                p.right
            };
            g.main = Pane::over(right, 2);
            let want = if compact {
                detail_rows.min(2)
            } else {
                detail_rows
            };
            let d = want.min(g.main.list.height.saturating_sub(3));
            if d >= 2 {
                let l = g.main.list;
                g.main.list.height -= d;
                g.detail = Some(Rect::new(l.x, l.bottom() - d, l.width, d));
            }
        }
    }
    g
}

/// What a list row shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowKind {
    /// The `↑ n more` marker.
    Up(usize),
    /// Item `i` of the list.
    Item(usize),
    /// The `↓ n more` marker.
    Down(usize),
}

/// Rows of a scrolled list in `list`, top to bottom: (y, kind).
pub fn list_rows(list: Rect, v: &chrome::ScrollView) -> Vec<(u16, RowKind)> {
    let mut out = Vec::new();
    let mut y = list.y;
    if v.up() {
        out.push((y, RowKind::Up(v.above)));
        y += 1;
    }
    for i in v.offset..v.offset + v.rows {
        out.push((y, RowKind::Item(i)));
        y += 1;
    }
    if v.down() {
        out.push((y, RowKind::Down(v.below)));
    }
    out.retain(|(y, _)| *y < list.bottom());
    out
}

/// The item under row `y`, if any.
pub fn item_at(list: Rect, v: &chrome::ScrollView, y: u16) -> Option<usize> {
    list_rows(list, v).into_iter().find_map(|(ry, k)| match k {
        RowKind::Item(i) if ry == y => Some(i),
        _ => None,
    })
}

/// Whether (col, row) is inside `r`.
pub fn contains(r: Rect, col: u16, row: u16) -> bool {
    col >= r.x && col < r.right() && row >= r.y && row < r.bottom()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_panes_at_100x30_with_detail() {
        let g = compute(Rect::new(0, 0, 100, 30), Mode::Dashboard, 5);
        let left = g.left.unwrap();
        assert_eq!(left.title, Rect::new(1, 5, 29, 1));
        assert_eq!(left.list, Rect::new(1, 7, 29, 14));
        assert_eq!(g.main.list, Rect::new(31, 7, 68, 9));
        assert_eq!(g.detail, Some(Rect::new(31, 16, 68, 5)));
    }

    #[test]
    fn detail_shrinks_before_the_list_and_compact_has_one_row() {
        let g = compute(Rect::new(0, 0, 100, 16), Mode::Dashboard, 7);
        assert!(g.main.list.height >= 3);
        let g = compute(Rect::new(0, 0, 80, 24), Mode::Dashboard, 7);
        assert!(g.compact && g.left.is_none());
        assert_eq!(g.detail.map(|d| d.height), Some(2));
    }

    #[test]
    fn search_gets_a_column_row_when_tall_enough() {
        let g = compute(Rect::new(0, 0, 100, 30), Mode::Search, 0);
        assert!(g.columns.is_some());
        for h in 8..30 {
            let g = compute(Rect::new(0, 0, 100, h), Mode::Search, 0);
            assert_eq!(g.columns.is_some(), g.layout.body.height >= 6, "h={h}");
            assert!(g.main.list.height >= 3, "h={h}");
        }
    }
}
