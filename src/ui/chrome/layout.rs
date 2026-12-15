//! Vertical regions of the framed screen and the two-pane split (SPEC §2,
//! "Small terminals"). Pure geometry: no drawing.

use super::LEFT_PANE_W;
use ratatui::layout::Rect;

/// What a screen wants; [`Layout::compute`] drops parts that do not fit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LayoutSpec {
    /// Header rows wanted (0–3).
    pub header_rows: u16,
    /// Shortcut-bar rows wanted (0–2).
    pub shortcut_rows: u16,
    /// Whether to show the status line.
    pub status: bool,
    /// Whether to show the 2-row command footer.
    pub footer: bool,
    /// Body rows that must stay (pane title + rule + 3 list rows).
    pub min_body: u16,
    /// Extra body rows kept for the detail strip before the status line and
    /// header rows 2–3 are allowed back.
    pub detail_reserve: u16,
}

impl Default for LayoutSpec {
    fn default() -> Self {
        Self {
            header_rows: 3,
            shortcut_rows: 2,
            status: true,
            footer: true,
            min_body: 5,
            detail_reserve: 5,
        }
    }
}

/// Where each region of the framed screen goes. Rects are interior rows
/// (between the left and right border cells, no padding); a dropped region
/// has height 0 / is `None`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Layout {
    /// The whole frame (outer border included).
    pub area: Rect,
    pub header: Rect,
    pub body: Rect,
    pub shortcuts: Rect,
    pub status: Option<Rect>,
    pub footer: Option<Rect>,
    /// Rows of every full-width `├─┤` rule, top to bottom.
    pub rules: Vec<u16>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Part {
    Header,
    Shortcut,
    Footer,
    Status,
}

/// Parts in keep-priority order: (part, rows incl. its rule, needs detail room).
fn wanted(spec: &LayoutSpec) -> Vec<(Part, u16, bool)> {
    let mut v = Vec::new();
    let hdr = spec.header_rows.min(3);
    let sc = spec.shortcut_rows.min(2);
    if hdr >= 1 {
        v.push((Part::Header, 2, false));
    }
    if sc >= 1 {
        v.push((Part::Shortcut, 2, false));
    }
    if spec.footer {
        v.push((Part::Footer, 3, false));
    }
    if sc >= 2 {
        v.push((Part::Shortcut, 1, false));
    }
    if spec.status {
        v.push((Part::Status, 2, true));
    }
    for _ in 1..hdr {
        v.push((Part::Header, 1, true));
    }
    v
}

impl Layout {
    /// Fit the regions into `area`. Parts are kept in priority order (header
    /// row 1, shortcut row 1, footer, shortcut row 2, status, header rows 2–3)
    /// and the first one that no longer fits drops itself and all after it.
    pub fn compute(area: Rect, spec: &LayoutSpec) -> Self {
        let avail = area.height.saturating_sub(2);
        let (mut used, mut hdr, mut sc, mut status, mut footer) = (0u16, 0u16, 0u16, false, false);
        for (part, cost, detail) in wanted(spec) {
            let floor = spec.min_body + if detail { spec.detail_reserve } else { 0 };
            if used + cost + floor > avail {
                break;
            }
            used += cost;
            match part {
                Part::Header => hdr += 1,
                Part::Shortcut => sc += 1,
                Part::Footer => footer = true,
                Part::Status => status = true,
            }
        }
        Self::place(area, avail - used, hdr, sc, status, footer)
    }

    fn place(area: Rect, body_h: u16, hdr: u16, sc: u16, status: bool, footer: bool) -> Self {
        let x = area.x.saturating_add(1);
        let w = area.width.saturating_sub(2);
        let row = |y: u16, h: u16| Rect::new(x, y, w, h);
        let mut y = area.y.saturating_add(1);
        let mut rules = Vec::new();
        let header = row(y, hdr);
        if hdr > 0 {
            y += hdr;
            rules.push(y);
            y += 1;
        }
        let body = row(y, body_h);
        y += body_h;
        let mut take = |h: u16, on: bool, rules: &mut Vec<u16>| {
            if !on {
                return row(y, 0);
            }
            rules.push(y);
            let r = row(y + 1, h);
            y += 1 + h;
            r
        };
        let shortcuts = take(sc, sc > 0, &mut rules);
        let status = Some(take(1, status, &mut rules)).filter(|r| r.height > 0);
        let footer = Some(take(2, footer, &mut rules)).filter(|r| r.height > 0);
        Self {
            area,
            header,
            body,
            shortcuts,
            status,
            footer,
            rules,
        }
    }

    /// The rule row directly above the body, or the top border row.
    pub fn above_body(&self) -> u16 {
        self.body.y.saturating_sub(1)
    }

    /// The rule row directly below the body, or the bottom border row.
    pub fn below_body(&self) -> u16 {
        self.body.bottom()
    }
}

/// Left pane width between its borders: 29, at most 40% of the total width.
pub fn left_pane_width(total: u16) -> u16 {
    LEFT_PANE_W.min((u32::from(total) * 40 / 100) as u16)
}

/// The two panes of a body: interior rects (no padding) and the divider column.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Panes {
    pub left: Rect,
    pub divider_x: u16,
    pub right: Rect,
}

/// Split a body rect (as in [`Layout::body`]) whose frame is `total` wide.
pub fn split_panes(body: Rect, total: u16) -> Panes {
    let lw = left_pane_width(total).min(body.width);
    let divider_x = body.x + lw;
    let right_x = divider_x.saturating_add(1).min(body.right());
    Panes {
        left: Rect::new(body.x, body.y, lw, body.height),
        divider_x,
        right: Rect::new(right_x, body.y, body.right() - right_x, body.height),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lay(h: u16) -> Layout {
        Layout::compute(Rect::new(0, 0, 100, h), &LayoutSpec::default())
    }

    #[test]
    fn full_layout_at_100x30() {
        let l = lay(30);
        assert_eq!(l.header, Rect::new(1, 1, 98, 3));
        assert_eq!(l.body, Rect::new(1, 5, 98, 16));
        assert_eq!(l.shortcuts, Rect::new(1, 22, 98, 2));
        assert_eq!(l.status, Some(Rect::new(1, 25, 98, 1)));
        assert_eq!(l.footer, Some(Rect::new(1, 27, 98, 2)));
        assert_eq!(l.rules, [4, 21, 24, 26]);
        assert_eq!((l.above_body(), l.below_body()), (4, 21));
    }

    #[test]
    fn short_terminals_drop_parts_in_spec_order() {
        // (height, header rows, status, shortcut rows, footer)
        let cases = [
            (24, 3, true, 2, true),
            (23, 2, true, 2, true),
            (22, 1, true, 2, true),
            (21, 1, false, 2, true),
            (15, 1, false, 2, true),
            (14, 1, false, 1, true),
            (11, 1, false, 1, false),
            (9, 1, false, 0, false),
            (8, 0, false, 0, false),
        ];
        for (h, hdr, status, sc, footer) in cases {
            let l = lay(h);
            assert_eq!(l.header.height, hdr, "h={h}");
            assert_eq!(l.status.is_some(), status, "h={h}");
            assert_eq!(l.shortcuts.height, sc, "h={h}");
            assert_eq!(l.footer.is_some(), footer, "h={h}");
            assert!(l.body.height >= 5, "h={h}");
            // regions tile the interior exactly
            let rows = l.header.height
                + l.body.height
                + l.shortcuts.height
                + l.status.map_or(0, |r| r.height)
                + l.footer.map_or(0, |r| r.height)
                + l.rules.len() as u16;
            assert_eq!(rows, h - 2, "h={h}");
        }
    }

    #[test]
    fn tiny_areas_do_not_underflow() {
        for h in 0..10 {
            for w in 0..5 {
                let l = Layout::compute(Rect::new(0, 0, w, h), &LayoutSpec::default());
                assert!(l.body.height <= h);
                let p = split_panes(l.body, w);
                assert!(p.right.right() <= l.body.right().max(p.right.x));
            }
        }
    }

    #[test]
    fn pane_split() {
        assert_eq!(left_pane_width(100), 29);
        assert_eq!(left_pane_width(60), 24);
        let p = split_panes(Rect::new(1, 5, 98, 10), 100);
        assert_eq!(p.left, Rect::new(1, 5, 29, 10));
        assert_eq!(p.divider_x, 30);
        assert_eq!(p.right, Rect::new(31, 5, 68, 10));
    }
}
