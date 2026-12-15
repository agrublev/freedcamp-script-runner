//! The multi-select screen: rows of `[✓]` / `[ ]` checkboxes.

use super::App;
use super::screen::{self, Base, Title, key, pointer};
use crate::ui::chrome::{self, ellipsize, pad, put};
use crate::ui::dashboard::{KeyHelp, RowKind, contains, item_at, list_rows};
use crate::ui::theme::Role;
use crate::ui::{Input, Picker, nav::Cancel};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;

/// The multi-select screen. Returns the checked indexes in order.
#[derive(Debug, Clone)]
pub struct MultiScreen {
    base: Base,
    question: String,
    items: Vec<String>,
    checked: Vec<bool>,
    sel: usize,
    off: usize,
}

impl MultiScreen {
    /// `preselected` indexes start checked (out-of-range ones are ignored).
    pub fn new(app: App, question: &str, items: Vec<String>, preselected: &[usize]) -> Self {
        let mut checked = vec![false; items.len()];
        for &i in preselected {
            if let Some(c) = checked.get_mut(i) {
                *c = true;
            }
        }
        Self {
            base: Base::new(app, "Space checks · a checks all · Enter confirms."),
            question: question.into(),
            items,
            checked,
            sel: 0,
            off: 0,
        }
    }

    /// Index of the highlighted row.
    pub fn selected(&self) -> usize {
        self.sel
    }
    /// The checked indexes in order.
    pub fn checked(&self) -> Vec<usize> {
        (0..self.items.len()).filter(|&i| self.checked[i]).collect()
    }
    /// The status-line message.
    pub fn status(&self) -> &chrome::StatusMsg {
        &self.base.status
    }

    /// The key table (shortcut bar and behaviour).
    pub fn keys(&self) -> Vec<KeyHelp> {
        vec![
            key("Space", "Check", "Check / uncheck the highlighted row"),
            key(
                "a",
                "All",
                "Check all (or uncheck all when all are checked)",
            ),
            key(
                "Enter",
                "Confirm",
                "Confirm the checked rows (none is fine)",
            ),
            key("↑↓", "Move", "Move (wraps; mouse wheel too)"),
            self.base.esc_key(None),
            key("q", "Quit", "Quit (Ctrl+C too)"),
            key("PgUp/PgDn", "", "Move one page"),
            key("Home/End", "", "First / last row"),
            key("click", "", "Check / uncheck the clicked row"),
        ]
    }

    fn view(&self, h: u16) -> chrome::ScrollView {
        chrome::scroll_view(self.sel, self.items.len(), h as usize, self.off)
    }

    fn step(&mut self, d: isize, wrap: bool) {
        let n = self.items.len() as isize;
        if n == 0 {
            return;
        }
        let t = self.sel as isize + d;
        self.sel = if wrap {
            t.rem_euclid(n)
        } else {
            t.clamp(0, n - 1)
        } as usize;
    }

    fn toggle(&mut self, i: usize) {
        if let Some(c) = self.checked.get_mut(i) {
            *c = !*c;
        }
    }

    fn toggle_all(&mut self) {
        let all = self.checked.iter().all(|c| *c);
        self.checked.iter_mut().for_each(|c| *c = !all);
    }

    fn click(&mut self, col: u16, row: u16, area: Rect) {
        if chrome::too_small(area) {
            return;
        }
        let list = screen::geo(area, &self.keys(), &self.title()).body;
        if contains(list, col, row)
            && let Some(i) = item_at(list, &self.view(list.height), row)
        {
            self.sel = i;
            self.toggle(i);
        }
    }

    fn char_key(&mut self, c: char) -> Option<Option<Vec<usize>>> {
        match c {
            ' ' => self.toggle(self.sel),
            'a' => self.toggle_all(),
            'q' => return self.base.quit(),
            _ => self.base.no_shortcut(c),
        }
        None
    }

    fn draw_row(&self, buf: &mut Buffer, row: Rect, i: usize) {
        let t = self.base.theme();
        let selected = i == self.sel;
        let (ptr, ptr_st, label_st) = pointer(selected, t);
        screen::band(buf, row, selected, t);
        let c = pad(row);
        let end = c.right();
        let mut x = put(buf, c.x, c.y, ptr, c.width as usize, ptr_st);
        let (boxed, role) = if self.checked[i] {
            ("[✓] ", Role::Ok)
        } else {
            ("[ ] ", Role::Muted)
        };
        x = put(
            buf,
            x,
            c.y,
            boxed,
            end.saturating_sub(x) as usize,
            t.fg(role),
        );
        let left = end.saturating_sub(x) as usize;
        put(
            buf,
            x,
            c.y,
            &ellipsize(&self.items[i], left),
            left,
            label_st,
        );
        if selected {
            chrome::flatten_band(buf, row, t);
        }
    }
}

impl MultiScreen {
    /// The question title (`n/total selected`, `n` padded so the width
    /// never changes while checking).
    fn title(&self) -> Title<'_> {
        let n = self.checked.iter().filter(|c| **c).count();
        let total = self.items.len();
        let w = total.to_string().len();
        Title {
            question: &self.question,
            suffix: format!("{n:>w$}/{total} selected"),
            danger: false,
        }
    }

    /// Whether the screen ended with `q` / Ctrl+C (the command stops).
    pub fn quit_pressed(&self) -> bool {
        self.base.quit_key
    }
}

impl Picker for MultiScreen {
    type Out = Vec<usize>;

    fn handle(&mut self, input: Input, area: Rect) -> Option<Option<Vec<usize>>> {
        self.base.area = area;
        let page = (screen::geo(area, &self.keys(), &self.title()).body.height as isize - 1).max(1);
        match input {
            Input::CtrlC => return self.base.quit(),
            Input::Esc => return self.base.esc(),
            Input::Enter => return Some(Some(self.checked())),
            Input::Up | Input::ScrollUp => self.step(-1, true),
            Input::Down | Input::ScrollDown => self.step(1, true),
            Input::PageUp => self.step(-page, false),
            Input::PageDown => self.step(page, false),
            Input::Home => self.step(isize::MIN / 2, false),
            Input::End => self.step(isize::MAX / 2, false),
            Input::Char(c) => return self.char_key(c),
            Input::Click { col, row } => self.click(col, row, area),
            _ => {}
        }
        None
    }

    fn render(&mut self, area: Rect, buf: &mut Buffer) {
        self.base.area = area;
        let title = self.title();
        let cmd = self.base.app.command.clone();
        let keys = self.keys();
        let Some(g) = screen::draw(buf, area, &self.base, &title, &keys, &cmd) else {
            return;
        };
        let list = g.body;
        let v = self.view(list.height);
        self.off = v.offset;
        let t = self.base.theme();
        if self.items.is_empty() {
            chrome::draw_centered(buf, list, "Nothing to choose", t.fg(Role::Muted));
        }
        for (y, kind) in list_rows(list, &v) {
            let row = Rect::new(list.x, y, list.width, 1);
            match kind {
                RowKind::Up(k) => chrome::draw_scroll_marker(buf, row, true, k, t),
                RowKind::Down(k) => chrome::draw_scroll_marker(buf, row, false, k, t),
                RowKind::Item(i) => self.draw_row(buf, row, i),
            }
        }
    }

    fn screen_id(&self) -> u64 {
        self.base.screen_id()
    }

    fn cancel(&self) -> Cancel {
        self.base.cancel
    }
}
