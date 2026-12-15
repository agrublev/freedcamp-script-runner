//! The key tables (one source for the shortcut bar and the help viewer) and
//! dashboard-mode key handling.

use super::geometry::{self, contains};
use super::model::{Focus, Mode};
use super::{Dashboard, SEARCH_HINT, Severity};
use crate::ui::Input;
use crate::ui::chrome::{self, Shortcut};
use crate::ui::nav::Cancel;
use ratatui::layout::Rect;

/// One key of a table: `bar` is the short shortcut-bar label (empty = help
/// viewer only), `help` the help-viewer description.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyHelp {
    pub key: String,
    pub bar: String,
    pub help: String,
}

fn k(key: impl Into<String>, bar: &str, help: &str) -> KeyHelp {
    KeyHelp {
        key: key.into(),
        bar: bar.into(),
        help: help.into(),
    }
}

/// Esc on a screen opened from the menu.
fn esc_back() -> KeyHelp {
    k("Esc", "Back", "Back to the menu")
}

/// Dashboard-mode keys. `groups` sizes the digit range; `compact` turns
/// ←→ into group switching; `back` (opened from the menu) makes Esc go back.
pub fn dashboard_keys(groups: usize, compact: bool, back: bool) -> Vec<KeyHelp> {
    let mut v = vec![
        k(
            "Enter",
            "Run",
            "Run the selected entry (left pane: open the list)",
        ),
        k("/", "Search", "Search every entry, with Tab completion"),
    ];
    v.push(k("?", "Help", "Show this help"));
    if back {
        v.extend([esc_back(), k("q", "Quit", "Quit fsr (Ctrl+C too)")]);
    } else {
        v.push(k("q", "Quit", "Quit (Esc and Ctrl+C too)"));
    }
    match groups.min(9) {
        0 => {}
        1 => v.push(k("1", "Group", "Jump to the group")),
        n => v.push(k(format!("1-{n}"), "Group", "Jump to that group")),
    }
    if compact {
        v.push(k("←→", "Prev/Next", "Previous / next group (Tab too)"));
    } else {
        v.push(k("←→", "Pane", "Switch pane (Tab too)"));
    }
    v.extend([
        k(
            "y",
            "Copy cmd",
            "Copy the selected command to the clipboard",
        ),
        k(
            "↑↓",
            "",
            "Move in the focused list (wraps; mouse wheel too)",
        ),
        k("PgUp/PgDn", "Page", "Move one page"),
        k("Home/End", "First/Last", "First / last entry"),
        k("letter", "", "Run the entry that shows that [letter]"),
        k(
            "click",
            "",
            "Click a group to select it, an entry to run it",
        ),
    ]);
    v
}

/// Search-mode keys. `search_only` pickers cancel on Esc, or go back to
/// the menu when `back`.
pub fn search_keys(search_only: bool, back: bool) -> Vec<KeyHelp> {
    let esc = if search_only && back {
        esc_back()
    } else if search_only {
        k("Esc", "Cancel", "Cancel")
    } else {
        k(
            "Esc",
            "Back",
            "Leave search (Backspace on an empty query too)",
        )
    };
    let (enter, enter_help) = if search_only {
        ("Select", "Choose the selected match")
    } else {
        ("Run", "Run the selected match")
    };
    vec![
        k("Enter", enter, enter_help),
        k("Tab", "Complete", "Complete the query to the selected name"),
        k("↑↓", "Move", "Move (wraps; mouse wheel too)"),
        k("PgUp/PgDn", "Page", "Move one page"),
        k("Ctrl+U", "Clear", "Clear the query"),
        esc,
        k("type", "", "Filter every entry of every group"),
        k("Ctrl+C", "", "Quit"),
    ]
}

/// Help-viewer keys (shortcut bar only).
pub fn help_bar() -> Vec<Shortcut> {
    vec![
        Shortcut::new("↑↓/PgUp/PgDn", "Scroll"),
        Shortcut::new("any key", "Close"),
    ]
}

/// The bar items of a table (entries with a bar label).
pub fn bar_of(keys: &[KeyHelp]) -> Vec<Shortcut> {
    keys.iter()
        .filter(|k| !k.bar.is_empty())
        .map(|k| Shortcut::new(k.key.clone(), k.bar.clone()))
        .collect()
}

impl Dashboard {
    /// Rows of one page in the focused list at `area`.
    pub(super) fn page(&self, area: Rect) -> usize {
        let g = self.geo(area);
        let list = match (self.mode, self.focus, g.left) {
            (Mode::Dashboard, Focus::Left, Some(l)) => l.list,
            _ => g.main.list,
        };
        (list.height as usize).saturating_sub(1).max(1)
    }

    fn items_len(&self) -> usize {
        self.groups.get(self.group).map_or(0, |g| g.items.len())
    }

    fn set_group(&mut self, g: usize) {
        if g < self.groups.len() && g != self.group {
            self.group = g;
            self.right_off = 0;
        }
    }

    fn left_focused(&self) -> bool {
        self.focus == Focus::Left && !self.compact()
    }

    /// Move the focused list by `delta`, wrapping when `wrap`, else clamping.
    fn step(&mut self, delta: isize, wrap: bool) {
        let left = self.left_focused();
        let (cur, n) = if left {
            (self.group, self.groups.len())
        } else {
            (self.item(), self.items_len())
        };
        let Some(next) = moved(cur, n, delta, wrap) else {
            return;
        };
        if left {
            self.set_group(next);
        } else if let Some(s) = self.item.get_mut(self.group) {
            *s = next;
        }
    }

    fn switch(&mut self, to: Option<Focus>) {
        if self.compact() {
            let n = self.groups.len();
            let d = if to == Some(Focus::Left) { -1 } else { 1 };
            if let Some(g) = moved(self.group, n, d, true) {
                self.set_group(g);
            }
            return;
        }
        self.focus = to.unwrap_or(match self.focus {
            Focus::Left => Focus::Right,
            Focus::Right => Focus::Left,
        });
    }

    fn run_selected(&self) -> Option<Option<String>> {
        self.selected().map(|e| Some(e.name.clone()))
    }

    pub(super) fn dashboard_key(&mut self, input: Input, area: Rect) -> Option<Option<String>> {
        let page = self.page(area) as isize;
        match input {
            Input::Up | Input::ScrollUp => self.step(-1, true),
            Input::Down | Input::ScrollDown => self.step(1, true),
            Input::PageUp => self.step(-page, false),
            Input::PageDown => self.step(page, false),
            Input::Home => self.step(isize::MIN / 2, false),
            Input::End => self.step(isize::MAX / 2, false),
            Input::Left => self.switch(Some(Focus::Left)),
            Input::Right => self.switch(Some(Focus::Right)),
            Input::Tab => self.switch(None),
            Input::Enter if self.left_focused() => self.focus = Focus::Right,
            Input::Enter => return self.run_selected(),
            Input::Esc => return self.cancel_with(Cancel::Back),
            Input::Char(c) => return self.char_key(c),
            Input::Click { col, row } => return self.click(col, row, area),
            _ => {}
        }
        None
    }

    fn char_key(&mut self, c: char) -> Option<Option<String>> {
        match c {
            'q' => return self.cancel_with(Cancel::Quit),
            '/' => {
                self.mode = Mode::Search;
                self.search = Default::default();
                self.set_status(SEARCH_HINT, Severity::Info);
            }
            '?' => {
                self.mode = Mode::Help;
                self.help_off = 0;
            }
            'y' => self.copy_selected(),
            '1'..='9' => {
                let g = c as usize - '1' as usize;
                if g < self.groups.len() {
                    self.set_group(g);
                    self.focus = Focus::Right;
                } else {
                    self.set_status(format!("No group {c} — press ? for help"), Severity::Warn);
                }
            }
            _ => {
                let hit = self
                    .groups
                    .iter()
                    .flat_map(|g| &g.items)
                    .find(|e| e.hotkey == Some(c));
                if let Some(e) = hit {
                    return Some(Some(e.name.clone()));
                }
                self.set_status(
                    format!("No shortcut for \"{c}\" — press ? for help"),
                    Severity::Warn,
                );
            }
        }
        None
    }

    fn click(&mut self, col: u16, row: u16, area: Rect) -> Option<Option<String>> {
        if chrome::too_small(area) {
            return None;
        }
        let g = self.geo(area);
        if let Some(l) = g.left
            && contains(l.list, col, row)
        {
            let v = self.left_view(l.list.height);
            if let Some(i) = geometry::item_at(l.list, &v, row) {
                self.set_group(i);
                self.focus = Focus::Left;
            }
            return None;
        }
        if g.compact && contains(g.main.title, col, row) {
            let (prev, next) = self.compact_arrows(g.main.title);
            if col == prev {
                self.switch(Some(Focus::Left));
            } else if col == next {
                self.switch(Some(Focus::Right));
            }
            return None;
        }
        if contains(g.main.list, col, row) {
            let v = self.right_view(g.main.list.height);
            if let Some(i) = geometry::item_at(g.main.list, &v, row) {
                if let Some(s) = self.item.get_mut(self.group) {
                    *s = i;
                }
                self.focus = Focus::Right;
                return self.run_selected();
            }
        }
        None
    }

    /// Scroll view of the left pane for a list `h` rows tall.
    pub(super) fn left_view(&self, h: u16) -> chrome::ScrollView {
        chrome::scroll_view(self.group, self.groups.len(), h as usize, self.left_off)
    }

    /// Scroll view of the entries for a list `h` rows tall.
    pub(super) fn right_view(&self, h: u16) -> chrome::ScrollView {
        chrome::scroll_view(self.item(), self.items_len(), h as usize, self.right_off)
    }
}

/// `cur` moved by `delta` in a list of `n`: wraps or clamps; `None` if empty.
pub(super) fn moved(cur: usize, n: usize, delta: isize, wrap: bool) -> Option<usize> {
    if n == 0 {
        return None;
    }
    let n = n as isize;
    let t = cur as isize + delta;
    Some(if wrap {
        t.rem_euclid(n)
    } else {
        t.clamp(0, n - 1)
    } as usize)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn moved_wraps_or_clamps() {
        assert_eq!(moved(0, 3, -1, true), Some(2));
        assert_eq!(moved(2, 3, 1, true), Some(0));
        assert_eq!(moved(1, 3, -9, false), Some(0));
        assert_eq!(moved(1, 3, isize::MAX / 2, false), Some(2));
        assert_eq!(moved(0, 0, 1, true), None);
    }

    #[test]
    fn bar_skips_help_only_keys() {
        let bar = bar_of(&dashboard_keys(7, false, false));
        let keys: Vec<_> = bar.iter().map(|s| s.key.as_str()).collect();
        assert_eq!(
            keys,
            [
                "Enter",
                "/",
                "?",
                "q",
                "1-7",
                "←→",
                "y",
                "PgUp/PgDn",
                "Home/End"
            ]
        );
    }
}
