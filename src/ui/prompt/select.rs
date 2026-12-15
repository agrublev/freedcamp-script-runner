//! The select screen: one question, a list of choices with digits and
//! hotkeys, a detail strip for the selected choice.

use super::App;
use super::screen::{self, Base, Title, key, pointer};
use crate::ui::chrome::{self, ellipsize, pad, put, width};
use crate::ui::dashboard::{KeyHelp, RowKind, contains, icon2, item_at, list_rows};
use crate::ui::theme::Role;
use crate::ui::{Input, Picker, nav::Cancel};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Style;

/// Cap of the label column on narrow lists (wider lists allow half their
/// width, see [`label_col`]).
const LABEL_MAX: usize = 24;

/// Width of the label column: the widest label, capped at [`LABEL_MAX`] or
/// half the list width, whichever is larger.
pub fn label_col(widest: usize, list_w: usize) -> usize {
    widest.min(LABEL_MAX.max(list_w / 2))
}
/// Most wrapped detail rows.
const DETAIL_MAX: usize = 3;

/// One answer of a select screen.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Choice {
    pub label: String,
    /// Single-codepoint width-2 emoji; empty = none.
    pub icon: String,
    /// One line right of the label (muted, clipped with `…`).
    pub summary: String,
    /// Wrapped under the list while this choice is selected.
    pub detail: String,
    /// Letter that chooses it immediately (never `q` or a digit).
    pub hotkey: Option<char>,
    /// Footer command while selected; `None` = the app's command.
    pub command: Option<String>,
}

impl Choice {
    /// A choice shown as `label`.
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            ..Self::default()
        }
    }
    /// Set the icon.
    pub fn icon(mut self, icon: impl Into<String>) -> Self {
        self.icon = icon.into();
        self
    }
    /// Set the summary.
    pub fn summary(mut self, s: impl Into<String>) -> Self {
        self.summary = s.into();
        self
    }
    /// Set the detail text.
    pub fn detail(mut self, s: impl Into<String>) -> Self {
        self.detail = s.into();
        self
    }
    /// Set the hotkey letter.
    pub fn hotkey(mut self, c: char) -> Self {
        self.hotkey = Some(c);
        self
    }
    /// Set the footer command.
    pub fn command(mut self, c: impl Into<String>) -> Self {
        self.command = Some(c.into());
        self
    }
}

/// Drop hotkeys that are `q`, not a letter, or already taken.
fn sanitize(choices: &mut [Choice]) {
    let mut seen = Vec::new();
    for c in choices {
        if let Some(k) = c.hotkey {
            if k == 'q' || !k.is_alphabetic() || seen.contains(&k) {
                c.hotkey = None;
            } else {
                seen.push(k);
            }
        }
    }
}

/// The select screen. Returns the chosen index.
#[derive(Debug, Clone)]
pub struct SelectScreen {
    base: Base,
    question: String,
    choices: Vec<Choice>,
    sel: usize,
    off: usize,
}

impl SelectScreen {
    /// `default` is preselected (clamped). Invalid hotkeys are dropped.
    pub fn new(app: App, question: &str, mut choices: Vec<Choice>, default: usize) -> Self {
        sanitize(&mut choices);
        let sel = default.min(choices.len().saturating_sub(1));
        Self {
            base: Base::new(app, "Pick one and press Enter."),
            question: question.into(),
            choices,
            sel,
            off: 0,
        }
    }

    /// The choices (after hotkey sanitizing).
    pub fn choices(&self) -> &[Choice] {
        &self.choices
    }
    /// Index of the selected choice.
    pub fn selected(&self) -> usize {
        self.sel
    }
    /// The status-line message.
    pub fn status(&self) -> &chrome::StatusMsg {
        &self.base.status
    }

    /// The key table (shortcut bar and behaviour).
    pub fn keys(&self) -> Vec<KeyHelp> {
        let n = self.choices.len().min(9);
        let digits = if n <= 1 {
            "1".to_string()
        } else {
            format!("1-{n}")
        };
        vec![
            key("Enter", "Choose", "Choose the selected answer"),
            key("↑↓", "Move", "Move (wraps; mouse wheel too)"),
            key(&digits, "Pick", "Choose that answer"),
            self.base.esc_key(None),
            key("q", "Quit", "Quit (Ctrl+C too)"),
            key("Home/End", "", "First / last answer"),
            key("letter", "", "Choose the answer that shows that [letter]"),
            key("click", "", "Choose the clicked answer"),
        ]
    }

    /// The footer command of the selected choice.
    pub fn command(&self) -> String {
        self.choices
            .get(self.sel)
            .and_then(|c| c.command.clone())
            .unwrap_or_else(|| self.base.app.command.clone())
    }

    /// (list rows, detail strip incl. its rule) inside `body`.
    pub fn regions(&self, body: Rect) -> (Rect, Option<Rect>) {
        let w = body.width.saturating_sub(2) as usize;
        let d = self
            .choices
            .iter()
            .map(|c| screen::wrap_clip(&c.detail, w, DETAIL_MAX).len())
            .max()
            .unwrap_or(0);
        let n = self.choices.len() as u16;
        let keep = n.clamp(1, 3);
        let want = if d == 0 { 0 } else { 1 + d as u16 };
        let strip = want.min(body.height.saturating_sub(keep + 1));
        if strip < 2 {
            return (body, None);
        }
        let list_h = n.min(body.height - strip - 1);
        let list = Rect::new(body.x, body.y, body.width, list_h);
        let gap = u16::from(body.height > list_h + strip);
        let y = body.y + list_h + gap;
        (list, Some(Rect::new(body.x, y, body.width, strip)))
    }

    fn view(&self, h: u16) -> chrome::ScrollView {
        chrome::scroll_view(self.sel, self.choices.len(), h as usize, self.off)
    }

    fn step(&mut self, d: isize) {
        let n = self.choices.len() as isize;
        if n > 0 {
            self.sel = (self.sel as isize + d).rem_euclid(n) as usize;
        }
    }

    fn char_key(&mut self, c: char) -> Option<Option<usize>> {
        if c == 'q' {
            return self.base.quit();
        }
        if let Some(d) = c.to_digit(10).filter(|d| *d >= 1) {
            let i = d as usize - 1;
            if i < self.choices.len() {
                return Some(Some(i));
            }
            self.base.say(
                format!("No answer {c} — see the keys below"),
                chrome::Severity::Warn,
            );
            return None;
        }
        if let Some(i) = self.choices.iter().position(|x| x.hotkey == Some(c)) {
            return Some(Some(i));
        }
        self.base.no_shortcut(c);
        None
    }

    fn click(&mut self, col: u16, row: u16, area: Rect) -> Option<Option<usize>> {
        if chrome::too_small(area) {
            return None;
        }
        let (list, _) = self.regions(screen::geo(area, &self.keys(), &self.title()).body);
        if !contains(list, col, row) {
            return None;
        }
        let i = item_at(list, &self.view(list.height), row)?;
        Some(Some(i))
    }

    fn draw_row(&self, buf: &mut Buffer, row: Rect, i: usize, label_w: usize) {
        let t = self.base.theme();
        let ch = &self.choices[i];
        let selected = i == self.sel;
        let (ptr, ptr_st, label_st) = pointer(selected, t);
        screen::band(buf, row, selected, t);
        let c = pad(row);
        let end = c.right();
        let mut x = put(buf, c.x, c.y, ptr, c.width as usize, ptr_st);
        let digit = if i < 9 {
            format!("{} ", i + 1)
        } else {
            "  ".into()
        };
        x = put(
            buf,
            x,
            c.y,
            &digit,
            end.saturating_sub(x) as usize,
            t.fg(Role::Muted),
        );
        if self.choices.iter().any(|c| !c.icon.is_empty()) {
            put(
                buf,
                x,
                c.y,
                &icon2(&ch.icon),
                end.saturating_sub(x) as usize,
                Style::new(),
            );
            x = x.saturating_add(3);
        }
        let room = (end.saturating_sub(x) as usize).min(label_w);
        put(buf, x, c.y, &ellipsize(&ch.label, room), room, label_st);
        x = x.saturating_add(label_w as u16 + 2);
        let mut sum_end = end;
        if let Some(k) = ch.hotkey {
            let hk = format!("[{k}]");
            let rw = width(&hk) as u16;
            if end >= x.saturating_add(rw + 4) {
                put(buf, end - rw, c.y, &hk, rw as usize, t.fg(Role::Accent));
                sum_end = end - rw - 1;
            }
        }
        let left = sum_end.saturating_sub(x) as usize;
        let sum = ellipsize(&ch.summary, left);
        put(buf, x, c.y, &sum, left, t.fg(Role::Muted));
        if selected {
            chrome::flatten_band(buf, row, t);
        }
    }

    fn draw_detail(&self, buf: &mut Buffer, strip: Rect) {
        let t = self.base.theme();
        chrome::draw_pane_rule(buf, Rect { height: 1, ..strip }, t);
        let Some(ch) = self.choices.get(self.sel) else {
            return;
        };
        let c = pad(Rect::new(
            strip.x,
            strip.y + 1,
            strip.width,
            strip.height - 1,
        ));
        let lines = screen::wrap_clip(&ch.detail, c.width as usize, c.height as usize);
        for (n, line) in lines.iter().enumerate() {
            put(
                buf,
                c.x,
                c.y + n as u16,
                line,
                c.width as usize,
                t.fg(Role::Body),
            );
        }
    }
}

impl SelectScreen {
    /// The question title (`[1-n / Enter]`).
    fn title(&self) -> Title<'_> {
        let n = self.choices.len().min(9);
        let suffix = if n <= 1 {
            "[1 / Enter]".to_string()
        } else {
            format!("[1-{n} / Enter]")
        };
        Title {
            question: &self.question,
            suffix,
            danger: false,
        }
    }

    /// Whether the screen ended with `q` / Ctrl+C (the command stops).
    pub fn quit_pressed(&self) -> bool {
        self.base.quit_key
    }
}

impl Picker for SelectScreen {
    type Out = usize;

    fn handle(&mut self, input: Input, area: Rect) -> Option<Option<usize>> {
        self.base.area = area;
        match input {
            Input::CtrlC => return self.base.quit(),
            Input::Esc => return self.base.esc(),
            Input::Up | Input::ScrollUp => self.step(-1),
            Input::Down | Input::ScrollDown => self.step(1),
            Input::Home => self.sel = 0,
            Input::End => self.sel = self.choices.len().saturating_sub(1),
            Input::Enter if !self.choices.is_empty() => return Some(Some(self.sel)),
            Input::Char(c) => return self.char_key(c),
            Input::Click { col, row } => return self.click(col, row, area),
            _ => {}
        }
        None
    }

    fn render(&mut self, area: Rect, buf: &mut Buffer) {
        self.base.area = area;
        let title = self.title();
        let cmd = self.command();
        let keys = self.keys();
        let Some(g) = screen::draw(buf, area, &self.base, &title, &keys, &cmd) else {
            return;
        };
        let (list, strip) = self.regions(g.body);
        let v = self.view(list.height);
        self.off = v.offset;
        let label_w = self
            .choices
            .iter()
            .map(|c| width(&c.label))
            .max()
            .unwrap_or(0);
        let label_w = label_col(label_w, list.width as usize);
        let t = self.base.theme();
        for (y, kind) in list_rows(list, &v) {
            let row = Rect::new(list.x, y, list.width, 1);
            match kind {
                RowKind::Up(k) => chrome::draw_scroll_marker(buf, row, true, k, t),
                RowKind::Down(k) => chrome::draw_scroll_marker(buf, row, false, k, t),
                RowKind::Item(i) => self.draw_row(buf, row, i, label_w),
            }
        }
        if let Some(s) = strip {
            self.draw_detail(buf, s);
        }
    }

    fn screen_id(&self) -> u64 {
        self.base.screen_id()
    }

    fn cancel(&self) -> Cancel {
        self.base.cancel
    }
}
