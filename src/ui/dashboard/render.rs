//! Drawing the dashboard: chrome, both panes (or the compact column), the
//! detail strip, shortcut bar, status line and command footer.

use super::geometry::{self, Geo, Pane, RowKind};
use super::keys::{bar_of, dashboard_keys, help_bar, search_keys};
use super::model::{Entry, Focus, Mode};
use super::search::{col_width, icon2};
use super::{Dashboard, geometry::is_compact};
use crate::ui::chrome::{self, Header, ellipsize, pad, put, width};
use crate::ui::theme::Role;
use crate::ui::wrap;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::text::{Line, Span};

/// Cap of the right pane's label column.
const LABEL_MAX: usize = 24;
/// Most detail rows and code rows in the strip.
const DETAIL_MAX: usize = 3;
const CODE_MAX: usize = 3;

/// How a row is selected.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Sel {
    No,
    Focused,
    Unfocused,
}

impl Dashboard {
    /// Strip height wanted under the entries at `area` (rule included), the
    /// same for every entry so the list does not jump while moving.
    pub(super) fn detail_rows(&self, area: Rect) -> u16 {
        let entries = || self.groups.iter().flat_map(|g| &g.items);
        if is_compact(area) {
            let any = entries().any(|e| !e.detail.is_empty() || !e.summary.is_empty());
            return if any { 2 } else { 0 };
        }
        let body_w = area.width.saturating_sub(2);
        let right_w = body_w.saturating_sub(chrome::left_pane_width(area.width) + 1);
        let w = right_w.saturating_sub(2) as usize;
        let d = entries()
            .map(|e| detail_lines(e, w).len())
            .max()
            .unwrap_or(0);
        let c = entries().map(|e| code_lines(e).len()).max().unwrap_or(0);
        if d + c == 0 { 0 } else { (1 + d + c) as u16 }
    }

    pub(super) fn draw(&mut self, area: Rect, buf: &mut Buffer) {
        let t = self.theme;
        let geo = self.geo(area);
        let two = self.mode == Mode::Dashboard && !geo.compact;
        chrome::draw_skeleton(buf, &geo.layout, two, t);
        chrome::draw_header(buf, geo.layout.header, &self.header(), t);
        match self.mode {
            Mode::Dashboard => self.draw_dashboard(buf, &geo),
            Mode::Search => self.draw_search(buf, &geo),
            Mode::Help => self.draw_help(buf, &geo),
        }
        let bar = match self.mode {
            Mode::Dashboard => bar_of(&dashboard_keys(self.groups.len(), geo.compact, self.back)),
            Mode::Search => bar_of(&search_keys(self.search_only, self.back)),
            Mode::Help => help_bar(),
        };
        chrome::draw_shortcut_bar(buf, geo.layout.shortcuts, &bar, t);
        if let Some(s) = geo.layout.status {
            chrome::draw_status_line(buf, s, &self.status, t);
        }
        if let Some(f) = geo.layout.footer {
            let cmd = self
                .selected()
                .map(|e| e.command.clone())
                .unwrap_or_default();
            let hint = self.mode == Mode::Dashboard;
            chrome::draw_command_footer_with(buf, f, &self.labels.footer, &cmd, hint, t);
        }
    }

    fn header(&self) -> Header {
        let t = self.theme;
        let spans: Vec<Span<'static>> = self
            .ctx
            .third
            .iter()
            .map(|(s, r)| Span::styled(s.clone(), t.fg(*r)))
            .collect();
        Header {
            title: self.ctx.title.clone(),
            version: self.ctx.version.clone(),
            status: self.ctx.status.clone(),
            project: self.ctx.project.clone(),
            path: self.ctx.path.clone(),
            third: Line::from(spans),
        }
    }

    fn draw_dashboard(&mut self, buf: &mut Buffer, geo: &Geo) {
        if let Some(l) = geo.left {
            self.draw_left(buf, l);
            let title = format!("{} [→ / Enter]", self.labels.right);
            let focused = self.focus == Focus::Right;
            chrome::draw_pane_title(buf, geo.main.title, &title, focused, self.theme);
        } else {
            self.draw_compact_row(buf, geo.main.title);
        }
        rule_above(buf, geo.main, self.theme);
        self.draw_entries(buf, geo.main.list, geo.left.is_none());
        if let Some(d) = geo.detail {
            self.draw_detail(buf, d, geo.compact);
        }
    }

    fn draw_left(&mut self, buf: &mut Buffer, pane: Pane) {
        let t = self.theme;
        let n = self.groups.len();
        let title = match n.min(9) {
            0 => self.labels.left.clone(),
            1 => format!("{} [1]", self.labels.left),
            k => format!("{} [1-{k}]", self.labels.left),
        };
        let focused = self.focus == Focus::Left;
        chrome::draw_pane_title(buf, pane.title, &title, focused, t);
        rule_above(buf, pane, t);
        let v = self.left_view(pane.list.height);
        self.left_off = v.offset;
        for (y, kind) in geometry::list_rows(pane.list, &v) {
            let row = Rect::new(pane.list.x, y, pane.list.width, 1);
            match kind {
                RowKind::Up(k) => chrome::draw_scroll_marker(buf, row, true, k, t),
                RowKind::Down(k) => chrome::draw_scroll_marker(buf, row, false, k, t),
                RowKind::Item(i) => {
                    let sel = match (i == self.group, focused) {
                        (false, _) => Sel::No,
                        (true, true) => Sel::Focused,
                        (true, false) => Sel::Unfocused,
                    };
                    self.draw_group_row(buf, row, i, sel);
                }
            }
        }
    }

    fn draw_group_row(&self, buf: &mut Buffer, row: Rect, i: usize, sel: Sel) {
        let t = self.theme;
        let g = &self.groups[i];
        let (ptr, mut title_st) = pointer(sel, t);
        let tint = g.tint.map_or_else(|| t.icon_tint(i), |r| t.fg(r));
        if sel == Sel::No {
            // emoji ignore the foreground, so tint the title too
            title_st = tint;
        }
        if sel == Sel::Focused {
            chrome::draw_band(buf, row, t);
        }
        let c = pad(row);
        let end = c.right();
        let mut x = put(buf, c.x, c.y, ptr.0, c.width as usize, ptr.1);
        let digit = if i < 9 {
            (i + 1).to_string()
        } else {
            "·".into()
        };
        x = put(
            buf,
            x,
            c.y,
            &digit,
            end.saturating_sub(x) as usize,
            t.fg(Role::Muted),
        );
        x = put(
            buf,
            x + 1,
            c.y,
            &icon2(&g.icon),
            end.saturating_sub(x + 1) as usize,
            tint,
        );
        let left = end.saturating_sub(x + 1) as usize;
        put(buf, x + 1, c.y, &ellipsize(&g.title, left), left, title_st);
        if sel == Sel::Focused {
            chrome::flatten_band(buf, row, t);
        }
    }

    fn draw_entries(&mut self, buf: &mut Buffer, list: Rect, compact: bool) {
        let t = self.theme;
        let Some(g) = self.groups.get(self.group) else {
            chrome::draw_centered(buf, list, &self.labels.empty, t.fg(Role::Muted));
            return;
        };
        if g.items.is_empty() {
            chrome::draw_centered(buf, list, &self.labels.empty, t.fg(Role::Muted));
            return;
        }
        let label_w = col_width(g.items.iter().map(|e| e.label.as_str()), LABEL_MAX);
        let icons = g.items.iter().any(|e| !e.icon.is_empty());
        let focused = compact || self.focus == Focus::Right;
        let v = self.right_view(list.height);
        self.right_off = v.offset;
        let sel_i = self.item();
        let g = &self.groups[self.group];
        for (y, kind) in geometry::list_rows(list, &v) {
            let row = Rect::new(list.x, y, list.width, 1);
            match kind {
                RowKind::Up(k) => chrome::draw_scroll_marker(buf, row, true, k, t),
                RowKind::Down(k) => chrome::draw_scroll_marker(buf, row, false, k, t),
                RowKind::Item(i) => {
                    let sel = match (i == sel_i, focused) {
                        (false, _) => Sel::No,
                        (true, true) => Sel::Focused,
                        (true, false) => Sel::Unfocused,
                    };
                    self.draw_entry_row(buf, row, &g.items[i], (label_w, icons), sel);
                }
            }
        }
    }

    fn draw_entry_row(
        &self,
        buf: &mut Buffer,
        row: Rect,
        e: &Entry,
        (label_w, icons): (usize, bool),
        sel: Sel,
    ) {
        let t = self.theme;
        let (ptr, label_st) = pointer(sel, t);
        if sel == Sel::Focused {
            chrome::draw_band(buf, row, t);
        }
        let c = pad(row);
        let end = c.right();
        let mut x = put(buf, c.x, c.y, ptr.0, c.width as usize, ptr.1);
        if icons {
            put(
                buf,
                x,
                c.y,
                &icon2(&e.icon),
                end.saturating_sub(x) as usize,
                Style::new(),
            );
            x = x.saturating_add(3);
        }
        let room = (end.saturating_sub(x) as usize).min(label_w);
        put(buf, x, c.y, &ellipsize(&e.label, room), room, label_st);
        x = x.saturating_add(label_w as u16 + 2);
        let (right, right_st) = match e.hotkey {
            Some(k) => (format!("[{k}]"), t.fg(Role::Accent)),
            None => (e.meta.clone(), t.fg(Role::Muted)),
        };
        let rw = width(&right) as u16;
        let mut sum_end = end;
        if rw > 0 && end >= x.saturating_add(rw + 4) {
            put(buf, end - rw, c.y, &right, rw as usize, right_st);
            sum_end = end - rw - 1;
        }
        let left = sum_end.saturating_sub(x) as usize;
        put(
            buf,
            x,
            c.y,
            &ellipsize(&e.summary, left),
            left,
            t.fg(Role::Muted),
        );
        if sel == Sel::Focused {
            chrome::flatten_band(buf, row, t);
        }
    }

    /// The compact group row parts and the columns of `◂` and `▸`.
    pub(super) fn compact_arrows(&self, row: Rect) -> (u16, u16) {
        let (_, prev, next) = self.compact_parts(row);
        (prev, next)
    }

    fn compact_parts(&self, row: Rect) -> (Vec<(String, Style)>, u16, u16) {
        let t = self.theme;
        let c = pad(row);
        let word = format!("{}: ", self.labels.group_word);
        let Some(g) = self.groups.get(self.group) else {
            return (vec![(word, t.fg(Role::Muted))], u16::MAX, u16::MAX);
        };
        let count = format!(" {}/{} ", self.group + 1, self.groups.len());
        let icon = format!("{} ", icon2(&g.icon));
        let fixed = width(&word) + 1 + width(&count) + width(&icon) + 2;
        let title = ellipsize(&g.title, (c.width as usize).saturating_sub(fixed));
        let tint = g.tint.map_or_else(|| t.icon_tint(self.group), |r| t.fg(r));
        let prev = c.x + width(&word) as u16;
        let next = prev + (1 + width(&count) + width(&icon) + width(&title) + 1) as u16;
        let parts = vec![
            (word, t.fg(Role::Muted)),
            ("◂".to_string(), t.fg(Role::Accent)),
            (count, t.fg(Role::Muted)),
            (icon, tint),
            (title, t.bold(Role::Text)),
            (" ▸".to_string(), t.fg(Role::Accent)),
        ];
        (parts, prev, next)
    }

    fn draw_compact_row(&self, buf: &mut Buffer, row: Rect) {
        let c = pad(row);
        let (parts, _, _) = self.compact_parts(row);
        let mut x = c.x;
        for (s, st) in parts {
            x = put(buf, x, c.y, &s, c.right().saturating_sub(x) as usize, st);
        }
    }

    fn draw_detail(&self, buf: &mut Buffer, rect: Rect, compact: bool) {
        let t = self.theme;
        chrome::draw_pane_rule(buf, Rect { height: 1, ..rect }, t);
        let Some(e) = self.selected() else { return };
        let c = pad(Rect::new(rect.x, rect.y + 1, rect.width, rect.height - 1));
        let w = c.width as usize;
        if compact {
            let text = if e.detail.is_empty() {
                &e.summary
            } else {
                &e.detail
            };
            let one = text.split_whitespace().collect::<Vec<_>>().join(" ");
            put(buf, c.x, c.y, &ellipsize(&one, w), w, t.fg(Role::Body));
            return;
        }
        let mut y = c.y;
        for line in detail_lines(e, w) {
            if y >= c.bottom() {
                return;
            }
            put(buf, c.x, y, &line, w, t.fg(Role::Body));
            y += 1;
        }
        let Some((lang, _)) = &e.code else { return };
        let tag = if lang.is_empty() { "code" } else { lang };
        let indent = width(tag) as u16 + 2;
        for (n, line) in code_lines(e).iter().enumerate() {
            if y >= c.bottom() {
                return;
            }
            if n == 0 {
                put(buf, c.x, y, tag, w, t.fg(Role::Muted));
            }
            let left = c.right().saturating_sub(c.x + indent) as usize;
            put(
                buf,
                c.x + indent,
                y,
                &ellipsize(line, left),
                left,
                t.fg(Role::Teal),
            );
            y += 1;
        }
    }
}

/// Pointer text + style and the label style for a selection state.
fn pointer(sel: Sel, t: crate::ui::theme::Theme) -> ((&'static str, Style), Style) {
    match sel {
        Sel::Focused => (("▸ ", t.fg(Role::Accent)), t.bold(Role::Text)),
        Sel::Unfocused => (("▹ ", t.fg(Role::AccentSoft)), t.fg(Role::AccentSoft)),
        Sel::No => (("  ", Style::new()), t.fg(Role::Body)),
    }
}

/// The `─` rule on the row above a pane's list (when the pane has one).
fn rule_above(buf: &mut Buffer, pane: Pane, t: crate::ui::theme::Theme) {
    if pane.list.y > pane.title.y + 1 {
        chrome::draw_pane_rule(
            buf,
            Rect::new(pane.list.x, pane.list.y - 1, pane.list.width, 1),
            t,
        );
    }
}

/// The wrapped detail rows of `e` at width `w` (at most 3).
fn detail_lines(e: &Entry, w: usize) -> Vec<String> {
    if e.detail.trim().is_empty() || w == 0 {
        return Vec::new();
    }
    let one = e.detail.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut v = wrap(&one, w);
    if v.len() > DETAIL_MAX {
        v.truncate(DETAIL_MAX);
        if let Some(last) = v.last_mut() {
            *last = ellipsize(&format!("{last} …"), w);
        }
    }
    v
}

/// The first script lines of `e` (at most 3, blank lines skipped).
fn code_lines(e: &Entry) -> Vec<String> {
    e.code.as_ref().map_or_else(Vec::new, |(_, s)| {
        s.lines()
            .filter(|l| !l.trim().is_empty())
            .take(CODE_MAX)
            .map(|l| l.replace('\t', "    "))
            .collect()
    })
}
