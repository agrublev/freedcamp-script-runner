//! The help viewer (`?`): every key of the same tables the shortcut bar is
//! built from, plus every per-item hotkey. Scroll keys scroll; any other key
//! closes it.

use super::keys::{dashboard_keys, search_keys};
use super::model::Mode;
use super::search::col_width;
use super::{Dashboard, geometry};
use crate::ui::Input;
use crate::ui::chrome::{self, ellipsize, pad, put};
use crate::ui::theme::{Role, Theme};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;

/// One help line: a section heading or a key and what it does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HelpLine {
    Section(String),
    Key(String, String),
    Blank,
}

impl Dashboard {
    /// Every line of the help viewer.
    pub fn help_lines(&self) -> Vec<HelpLine> {
        let mut out = Vec::new();
        let section = |title: &str, keys: Vec<(String, String)>, out: &mut Vec<HelpLine>| {
            if keys.is_empty() {
                return;
            }
            if !out.is_empty() {
                out.push(HelpLine::Blank);
            }
            out.push(HelpLine::Section(title.into()));
            out.extend(keys.into_iter().map(|(k, h)| HelpLine::Key(k, h)));
        };
        let pairs = |v: Vec<super::KeyHelp>| v.into_iter().map(|k| (k.key, k.help)).collect();
        if !self.search_only {
            let any_hotkey = self
                .groups
                .iter()
                .flat_map(|g| &g.items)
                .any(|e| e.hotkey.is_some());
            let mut keys = dashboard_keys(self.groups.len(), self.compact(), self.back);
            // "letter" only means something when some entry shows a [letter].
            keys.retain(|k| any_hotkey || k.key != "letter");
            section("Dashboard", pairs(keys), &mut out);
        }
        section(
            "Search",
            pairs(search_keys(self.search_only, self.back)),
            &mut out,
        );
        if !self.search_only {
            let hot: Vec<(String, String)> = self
                .groups
                .iter()
                .flat_map(|g| &g.items)
                .filter_map(|e| {
                    let c = e.hotkey?;
                    Some((c.to_string(), format!("{} — {}", e.label, e.summary)))
                })
                .collect();
            section("Shortcuts", hot, &mut out);
        }
        out
    }

    fn help_max_off(&self, area: Rect) -> usize {
        let h = self.geo(area).main.list.height as usize;
        self.help_lines().len().saturating_sub(h)
    }

    pub(super) fn help_key(&mut self, input: Input, area: Rect) {
        let page = self.page(area);
        let max = self.help_max_off(area);
        let off = self.help_off;
        self.help_off = match input {
            Input::Up | Input::ScrollUp => off.saturating_sub(1),
            Input::Down | Input::ScrollDown => (off + 1).min(max),
            Input::PageUp => off.saturating_sub(page),
            Input::PageDown => (off + page).min(max),
            Input::Resize | Input::Other => off,
            _ => {
                self.mode = Mode::Dashboard;
                0
            }
        };
    }

    /// Draw the help title, rule and the scrolled key list.
    pub(super) fn draw_help(&mut self, buf: &mut Buffer, geo: &geometry::Geo) {
        let t = self.theme;
        let title = "◉ KEYBOARD SHORTCUTS";
        chrome::draw_pane_title(buf, geo.main.title, title, true, t);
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
        let lines = self.help_lines();
        let h = list.height as usize;
        let off = self.help_off.min(lines.len().saturating_sub(h));
        self.help_off = off;
        let key_w = col_width(
            lines.iter().filter_map(|l| match l {
                HelpLine::Key(k, _) => Some(k.as_str()),
                _ => None,
            }),
            16,
        );
        let below = lines.len().saturating_sub(off + h);
        for (r, line) in lines.iter().skip(off).take(h).enumerate() {
            let row = Rect::new(list.x, list.y + r as u16, list.width, 1);
            let marker_up = r == 0 && off > 0 && h >= 3;
            let marker_down = r + 1 == h && below > 0 && h >= 3;
            if marker_up || marker_down {
                let n = if marker_up { off + 1 } else { below + 1 };
                chrome::draw_scroll_marker(buf, row, marker_up, n, t);
                continue;
            }
            draw_line(buf, row, line, key_w, t);
        }
    }
}

fn draw_line(buf: &mut Buffer, row: Rect, line: &HelpLine, key_w: usize, t: Theme) {
    let c = pad(row);
    let w = c.width as usize;
    match line {
        HelpLine::Blank => {}
        HelpLine::Section(s) => {
            put(buf, c.x, c.y, &ellipsize(s, w), w, t.bold(Role::Text));
        }
        HelpLine::Key(k, h) => {
            let x = c.x + 2;
            let kw = key_w.min(w.saturating_sub(2));
            put(buf, x, c.y, &ellipsize(k, kw), kw, t.fg(Role::Accent));
            let hx = x.saturating_add(kw as u16 + 2);
            let left = c.right().saturating_sub(hx) as usize;
            put(buf, hx, c.y, &ellipsize(h, left), left, t.fg(Role::Body));
        }
    }
}
