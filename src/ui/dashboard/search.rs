//! Search mode: filter every entry of every group (`ui::fuzzy::rank`),
//! ghost completion with Tab, and the full-width result list.

use super::geometry::{self, RowKind, contains};
use super::keys::moved;
use super::model::Mode;
use super::{Dashboard, Entry, SEARCH_HINT, Severity};
use crate::ui::Input;
use crate::ui::chrome::{self, ellipsize, pad, put, width};
use crate::ui::theme::Role;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};

/// Columns of the icon before each result name (2-wide icon + a space).
const ICON_W: usize = 3;
/// Width caps of the NAME and GROUP columns.
const NAME_MAX: usize = 24;
const GROUP_MAX: usize = 20;

/// The last `max` display columns of `s` (keeps the cursor end visible).
fn tail(s: &str, max: usize) -> String {
    let mut w = 0;
    let mut out: Vec<char> = Vec::new();
    for c in s.chars().rev() {
        let cw = width(c.encode_utf8(&mut [0; 4]));
        if w + cw > max {
            break;
        }
        w += cw;
        out.push(c);
    }
    out.iter().rev().collect()
}

impl Dashboard {
    /// Every searchable entry as (group, item), in group order.
    fn all_entries(&self) -> Vec<(usize, usize)> {
        self.groups
            .iter()
            .enumerate()
            .filter(|(_, gr)| !gr.skip_search)
            .flat_map(|(g, gr)| (0..gr.items.len()).map(move |i| (g, i)))
            .collect()
    }

    /// Entries matching the query as (group, item): substring hits first,
    /// then fuzzy hits; everything when the query is empty.
    pub fn matches(&self) -> Vec<(usize, usize)> {
        let all = self.all_entries();
        if self.search.query.is_empty() {
            return all;
        }
        let entry = |&(g, i): &(usize, usize)| &self.groups[g].items[i];
        let (exact, fuzzy) = crate::ui::fuzzy::rank(
            &self.search.query,
            all.iter()
                .map(|p| (entry(p).name.as_str(), entry(p).summary.as_str())),
        );
        exact.into_iter().chain(fuzzy).map(|k| all[k]).collect()
    }

    /// Names of the current matches (for tests and callers).
    pub fn match_names(&self) -> Vec<String> {
        self.matches()
            .iter()
            .map(|&(g, i)| self.groups[g].items[i].name.clone())
            .collect()
    }

    /// The rest of the selected name when it starts with the query.
    pub fn ghost(&self) -> String {
        let Some(e) = self.selected() else {
            return String::new();
        };
        let n = self.search.query.chars().count();
        let head: String = e.name.chars().take(n).collect();
        if head.to_lowercase() == self.search.query.to_lowercase() {
            e.name.chars().skip(n).collect()
        } else {
            String::new()
        }
    }

    fn reset_search_sel(&mut self) {
        self.search.sel = 0;
        self.search.off = 0;
    }

    fn complete(&mut self) {
        let Some(&cur) = self.matches().get(self.search.sel) else {
            return;
        };
        let (g, i) = cur;
        self.search.query = self.groups[g].items[i].name.clone();
        self.search.sel = self.matches().iter().position(|&p| p == cur).unwrap_or(0);
    }

    fn leave_search(&mut self) -> Option<Option<String>> {
        if self.search_only {
            return self.cancel_with(crate::ui::nav::Cancel::Back);
        }
        self.mode = Mode::Dashboard;
        self.search = Default::default();
        if self.status.text == SEARCH_HINT {
            let welcome = self.labels.welcome.clone();
            self.set_status(welcome, Severity::Info);
        }
        None
    }

    fn search_step(&mut self, delta: isize, wrap: bool) {
        if let Some(s) = moved(self.search.sel, self.matches().len(), delta, wrap) {
            self.search.sel = s;
        }
    }

    pub(super) fn search_key(&mut self, input: Input, area: Rect) -> Option<Option<String>> {
        let page = self.page(area) as isize;
        match input {
            Input::Char(c) => {
                self.search.query.push(c);
                self.reset_search_sel();
            }
            Input::Backspace if self.search.query.is_empty() => {
                if !self.search_only {
                    return self.leave_search();
                }
            }
            Input::Backspace => {
                self.search.query.pop();
                self.reset_search_sel();
            }
            Input::CtrlU => {
                self.search.query.clear();
                self.reset_search_sel();
            }
            Input::Tab => self.complete(),
            Input::Up | Input::ScrollUp => self.search_step(-1, true),
            Input::Down | Input::ScrollDown => self.search_step(1, true),
            Input::PageUp => self.search_step(-page, false),
            Input::PageDown => self.search_step(page, false),
            Input::Home => self.search_step(isize::MIN / 2, false),
            Input::End => self.search_step(isize::MAX / 2, false),
            Input::Enter => return self.selected().map(|e| Some(e.name.clone())),
            Input::Esc => return self.leave_search(),
            Input::Click { col, row } => return self.search_click(col, row, area),
            _ => {}
        }
        None
    }

    fn search_click(&mut self, col: u16, row: u16, area: Rect) -> Option<Option<String>> {
        if chrome::too_small(area) {
            return None;
        }
        let list = self.geo(area).main.list;
        if !contains(list, col, row) {
            return None;
        }
        let v = self.search_view(list.height);
        let i = geometry::item_at(list, &v, row)?;
        self.search.sel = i;
        self.selected().map(|e| Some(e.name.clone()))
    }

    pub(super) fn search_view(&self, h: u16) -> chrome::ScrollView {
        let n = self.matches().len();
        chrome::scroll_view(self.search.sel, n, h as usize, self.search.off)
    }

    /// Draw the search row, column header, rule and result list.
    pub(super) fn draw_search(&mut self, buf: &mut Buffer, geo: &geometry::Geo) {
        let t = self.theme;
        let m = self.matches();
        self.draw_search_row(buf, geo.main.title, m.len());
        let list = geo.main.list;
        if list.y > geo.main.title.y + 1 {
            chrome::draw_pane_rule(
                buf,
                Rect {
                    y: list.y - 1,
                    ..list
                },
                t,
            );
        }
        let entries: Vec<(&Entry, usize)> = m
            .iter()
            .map(|&(g, i)| (&self.groups[g].items[i], g))
            .collect();
        let (name_w, group_w) = self.column_widths(&entries, list.width as usize);
        if let Some(c) = geo.columns {
            let c = pad(c);
            let st = t.bold(Role::Muted);
            let l = &self.labels;
            let nx = c.x + 2 + ICON_W as u16;
            let room_at = |x: u16| c.right().saturating_sub(x) as usize;
            put(buf, nx, c.y, &l.name_col, room_at(nx), st);
            if group_w > 0 {
                let gx = nx + 2 + name_w as u16;
                put(buf, gx, c.y, &l.group_col, group_w.min(room_at(gx)), st);
            }
            let sx = nx + 2 + (name_w + group_w) as u16 + if group_w > 0 { 2 } else { 0 };
            let room = c.right().saturating_sub(sx) as usize;
            put(buf, sx, c.y, &l.summary_col, room, st);
        }
        if entries.is_empty() {
            let msg = "No matches — Backspace to edit, Esc to leave search";
            chrome::draw_centered(buf, list, msg, t.fg(Role::Warn));
            return;
        }
        let v = self.search_view(list.height);
        self.search.off = v.offset;
        for (y, kind) in geometry::list_rows(list, &v) {
            let row = Rect::new(list.x, y, list.width, 1);
            match kind {
                RowKind::Up(n) => chrome::draw_scroll_marker(buf, row, true, n, t),
                RowKind::Down(n) => chrome::draw_scroll_marker(buf, row, false, n, t),
                RowKind::Item(i) => {
                    let (e, g) = entries[i];
                    let sel = i == self.search.sel;
                    self.draw_search_item(buf, row, e, g, sel, (name_w, group_w));
                }
            }
        }
    }

    /// Widths of the NAME and GROUP columns (GROUP is 0 when hidden). A list
    /// with no group column and no summaries (file pickers) lets names use
    /// the whole row.
    fn column_widths(&self, entries: &[(&Entry, usize)], row_w: usize) -> (usize, usize) {
        let names_only =
            self.labels.group_col.is_empty() && entries.iter().all(|(e, _)| e.summary.is_empty());
        // the row is padded by 1 on each side; then pointer and icon
        let cap = if names_only {
            row_w.saturating_sub(2 + 2 + ICON_W)
        } else {
            NAME_MAX
        };
        let name_w = col_width(entries.iter().map(|(e, _)| e.name.as_str()), cap).max(4);
        if self.labels.group_col.is_empty() {
            return (name_w, 0);
        }
        let titles = self.groups.iter().map(|g| g.title.as_str());
        let group_w = col_width(titles, GROUP_MAX.saturating_sub(3)).max(2) + 3;
        (name_w, group_w)
    }

    fn draw_search_row(&self, buf: &mut Buffer, row: Rect, n: usize) {
        let t = self.theme;
        let c = pad(row);
        if c.width == 0 || c.height == 0 {
            return;
        }
        let total = self.all_entries().len();
        let count = format!("{n}/{total}");
        let cw = width(&count) as u16;
        let room_right = c.width > cw + 6;
        let end = if room_right {
            c.right() - cw - 1
        } else {
            c.right()
        };
        if room_right {
            put(
                buf,
                c.right() - cw,
                c.y,
                &count,
                cw as usize,
                t.fg(Role::Muted),
            );
        }
        let mut x = put(buf, c.x, c.y, "/ ", 2, t.bold(Role::Accent));
        let room = end.saturating_sub(x) as usize;
        let q = tail(&self.search.query, room.saturating_sub(1));
        x = put(buf, x, c.y, &q, room, t.fg(Role::Text));
        x = put(
            buf,
            x,
            c.y,
            "█",
            end.saturating_sub(x) as usize,
            t.fg(Role::Accent),
        );
        let ghost = self.ghost();
        let left = end.saturating_sub(x) as usize;
        put(
            buf,
            x,
            c.y,
            &chrome::ellipsize(&ghost, left),
            left,
            t.fg(Role::Muted).add_modifier(Modifier::DIM),
        );
    }

    fn draw_search_item(
        &self,
        buf: &mut Buffer,
        row: Rect,
        e: &Entry,
        g: usize,
        sel: bool,
        widths: (usize, usize),
    ) {
        self.draw_search_item_cells(buf, row, e, g, sel, widths);
        if sel {
            chrome::flatten_band(buf, row, self.theme);
        }
    }

    fn draw_search_item_cells(
        &self,
        buf: &mut Buffer,
        row: Rect,
        e: &Entry,
        g: usize,
        sel: bool,
        (name_w, group_w): (usize, usize),
    ) {
        let t = self.theme;
        let c = pad(row);
        if sel {
            chrome::draw_band(buf, row, t);
        }
        let end = c.right();
        let ptr = if sel { "▸ " } else { "  " };
        let mut x = put(buf, c.x, c.y, ptr, c.width as usize, t.fg(Role::Accent));
        let icon = if e.icon.is_empty() {
            &self.groups[g].icon
        } else {
            &e.icon
        };
        put(
            buf,
            x,
            c.y,
            &icon2(icon),
            end.saturating_sub(x) as usize,
            Style::new(),
        );
        x = x.saturating_add(ICON_W as u16);
        let name = ellipsize(&e.name, name_w);
        let name_st = if sel {
            t.bold(Role::Text)
        } else {
            t.fg(Role::Body)
        };
        self.draw_highlighted(buf, x, c.y, &name, end, name_st);
        x = x.saturating_add(name_w as u16 + 2);
        if x >= end {
            return;
        }
        if group_w == 0 {
            let left = end.saturating_sub(x) as usize;
            let sum = ellipsize(&e.summary, left);
            put(buf, x, c.y, &sum, left, t.fg(Role::Muted));
            return;
        }
        let gr = &self.groups[g];
        let gtext = ellipsize(&format!("{} {}", icon2(&gr.icon), gr.title), group_w);
        put(
            buf,
            x,
            c.y,
            &gtext,
            end.saturating_sub(x) as usize,
            t.fg(Role::Muted),
        );
        x = x.saturating_add(group_w as u16 + 2);
        let left = end.saturating_sub(x) as usize;
        put(
            buf,
            x,
            c.y,
            &ellipsize(&e.summary, left),
            left,
            t.fg(Role::Muted),
        );
    }

    /// Draw `name` with the substring that matches the query in bold accent.
    fn draw_highlighted(&self, buf: &mut Buffer, x: u16, y: u16, name: &str, end: u16, st: Style) {
        let max = end.saturating_sub(x) as usize;
        put(buf, x, y, name, max, st);
        let q = self.search.query.to_lowercase();
        let low = name.to_lowercase();
        if q.is_empty() || low.len() != name.len() {
            return;
        }
        if let Some(at) = low
            .find(&q)
            .filter(|at| name.is_char_boundary(at + q.len()))
        {
            let hx = x + width(&name[..at]) as u16;
            let hit = &name[at..at + q.len()];
            let hl = self.theme.bold(Role::Accent);
            put(buf, hx, y, hit, end.saturating_sub(hx) as usize, hl);
        }
    }
}

/// Display width of the widest of `items`, capped at `max`.
pub(super) fn col_width<'a>(items: impl Iterator<Item = &'a str>, max: usize) -> usize {
    items.map(width).max().unwrap_or(0).min(max)
}

/// `icon` padded to 2 columns (width-1 symbols get a trailing space).
pub(crate) fn icon2(icon: &str) -> String {
    match width(icon) {
        0 => "  ".into(),
        1 => format!("{icon} "),
        _ => icon.to_string(),
    }
}
