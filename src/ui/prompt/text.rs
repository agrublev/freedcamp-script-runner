//! The text screen (and its secret variant): an input row `❯ value█`, then
//! warning and help lines. The default is shown prefilled (editable);
//! letters always type.

use super::screen::{self, Base, Title, key};
use super::{App, Text};
use crate::ui::chrome::{self, Severity, pad, put};
use crate::ui::dashboard::KeyHelp;
use crate::ui::theme::Role;
use crate::ui::{Input, Picker, nav::Cancel};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Modifier;
use unicode_width::UnicodeWidthChar;
use zeroize::Zeroizing;

/// Capacity reserved up front so typing a secret does not reallocate (a
/// reallocation would leave an un-zeroed copy behind).
const SECRET_CAP: usize = 1024;

/// The status shown when Enter is pressed on an empty value.
const EMPTY_WARNING: &str = "Type a value first";

/// One cursor stop: a character plus the zero-width marks after it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Cluster {
    start: usize,
    end: usize,
    width: usize,
}

fn clusters(s: &str) -> Vec<Cluster> {
    let mut v: Vec<Cluster> = Vec::new();
    for (i, c) in s.char_indices() {
        let w = c.width().unwrap_or(0);
        match v.last_mut() {
            Some(last) if w == 0 => last.end = i + c.len_utf8(),
            _ => v.push(Cluster {
                start: i,
                end: i + c.len_utf8(),
                width: w,
            }),
        }
    }
    v
}

/// The text / secret screen. Returns the value.
pub struct TextScreen {
    base: Base,
    spec: Text,
    secret: bool,
    value: Zeroizing<String>,
    /// Cursor position in clusters.
    cursor: usize,
}

impl std::fmt::Debug for TextScreen {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let value: &str = if self.secret { "<hidden>" } else { &self.value };
        f.debug_struct("TextScreen")
            .field("question", &self.spec.question)
            .field("secret", &self.secret)
            .field("value", &value)
            .finish_non_exhaustive()
    }
}

impl TextScreen {
    /// A text screen; the default is prefilled with the cursor at its end.
    pub fn new(app: App, spec: Text) -> Self {
        let value = Zeroizing::new(spec.default.clone());
        let cursor = clusters(&value).len();
        Self {
            base: Base::new(app, "Type and press Enter."),
            spec,
            secret: false,
            value,
            cursor,
        }
    }

    /// A secret screen: bullets only, no default, empty answers rejected.
    pub fn secret(app: App, question: &str, help: &str) -> Self {
        let mut spec = Text::new(question);
        if !help.is_empty() {
            spec.help = help.lines().map(String::from).collect();
        }
        Self {
            base: Base::new(app, "Type it and press Enter. It is never shown."),
            spec,
            secret: true,
            value: Zeroizing::new(String::with_capacity(SECRET_CAP)),
            cursor: 0,
        }
    }

    /// The current value (do not display it for a secret screen).
    pub fn value(&self) -> &str {
        &self.value
    }
    /// Cursor position, in characters (zero-width marks belong to the
    /// character before them).
    pub fn cursor(&self) -> usize {
        self.cursor
    }
    /// The status-line message.
    pub fn status(&self) -> &chrome::StatusMsg {
        &self.base.status
    }

    /// The key table (shortcut bar and behaviour).
    pub fn keys(&self) -> Vec<KeyHelp> {
        vec![
            key("Enter", "Submit", "Submit the value"),
            key("←→", "Move", "Move the cursor (Home/End too)"),
            key("Ctrl+U", "Clear", "Clear the value"),
            self.base.esc_key(self.spec.esc_skip.then_some("Skip")),
            key("Ctrl+C", "", "Quit"),
            key(
                "type",
                "",
                "Insert at the cursor (letters never act as shortcuts)",
            ),
        ]
    }

    /// The footer command.
    pub fn command(&self) -> String {
        match &self.spec.command {
            Some(t) if !self.secret => t.replace("{}", &self.value),
            _ => self.base.app.command.clone(),
        }
    }

    fn byte_at(&self, cursor: usize) -> usize {
        clusters(&self.value)
            .get(cursor)
            .map_or(self.value.len(), |c| c.start)
    }

    fn insert(&mut self, c: char) {
        let b = self.byte_at(self.cursor);
        if self.value.len() + c.len_utf8() > self.value.capacity() {
            // grow by hand: String would realloc and free the old buffer
            // unwiped; the old Zeroizing is wiped when it is dropped here
            let cap = (self.value.capacity() * 2).max(self.value.len() + c.len_utf8());
            let mut grown = Zeroizing::new(String::with_capacity(cap));
            grown.push_str(&self.value);
            self.value = grown;
        }
        self.value.insert(b, c);
        let after = b + c.len_utf8();
        self.cursor = clusters(&self.value)
            .iter()
            .take_while(|k| k.end <= after)
            .count();
    }

    fn backspace(&mut self) {
        if self.cursor == 0 {
            return;
        }
        let cl = clusters(&self.value)[self.cursor - 1];
        self.value.replace_range(cl.start..cl.end, "");
        self.cursor -= 1;
    }

    fn clear(&mut self) {
        self.value.clear();
        self.cursor = 0;
    }

    /// The status line's opening hint.
    fn welcome(&self) -> &'static str {
        if self.secret {
            "Type it and press Enter. It is never shown."
        } else {
            "Type and press Enter."
        }
    }

    /// After an edit, the empty-submit warning no longer applies.
    fn edited(&mut self) {
        if self.base.status.text == EMPTY_WARNING {
            self.base.say(self.welcome(), Severity::Info);
        }
    }

    fn submit(&mut self) -> Option<Option<Zeroizing<String>>> {
        if self.value.is_empty() && (self.secret || !self.spec.allow_empty) {
            self.base.say(EMPTY_WARNING, Severity::Warn);
            return None;
        }
        let mut out = Zeroizing::new(String::with_capacity(self.value.len()));
        out.push_str(&self.value);
        Some(Some(out))
    }

    /// Cells of the value as drawn: (text, width) per cluster.
    fn cells(&self) -> Vec<(String, usize)> {
        clusters(&self.value)
            .iter()
            .map(|c| {
                if self.secret {
                    ("•".to_string(), 1)
                } else {
                    (self.value[c.start..c.end].to_string(), c.width)
                }
            })
            .collect()
    }

    fn draw_input(&self, buf: &mut Buffer, row: Rect) {
        let t = self.base.theme();
        let c = pad(row);
        if c.height == 0 || c.width < 3 {
            return;
        }
        let x0 = put(buf, c.x, c.y, "❯ ", 2, t.fg(Role::Accent));
        let avail = c.right().saturating_sub(x0) as usize;
        let cells = self.cells();
        if cells.is_empty() && !self.spec.placeholder.is_empty() {
            put(buf, x0, c.y, "█", 1, t.fg(Role::Text));
            let ph = chrome::ellipsize(&self.spec.placeholder, avail.saturating_sub(1));
            put(
                buf,
                x0 + 1,
                c.y,
                &ph,
                avail.saturating_sub(1),
                t.fg(Role::Muted),
            );
            return;
        }
        let pre: usize = cells[..self.cursor].iter().map(|c| c.1).sum();
        let cur_w = cells.get(self.cursor).map_or(1, |c| c.1.max(1));
        let start = (pre + cur_w).saturating_sub(avail);
        let mut col = 0;
        let mut x = x0;
        for (i, (s, w)) in cells.iter().enumerate() {
            let at = col;
            col += w;
            if at < start {
                continue;
            }
            let mut st = t.fg(Role::Text);
            if i == self.cursor {
                st = st.add_modifier(Modifier::REVERSED);
            }
            x = put(buf, x, c.y, s, c.right().saturating_sub(x) as usize, st);
        }
        if self.cursor == cells.len() {
            put(
                buf,
                x,
                c.y,
                "█",
                c.right().saturating_sub(x) as usize,
                t.fg(Role::Text),
            );
        }
        if start > 0 {
            put(buf, x0, c.y, "…", 1, t.fg(Role::Muted));
        }
    }

    fn draw_notes(&self, buf: &mut Buffer, r: Rect) {
        let t = self.base.theme();
        let c = pad(r);
        let w = c.width as usize;
        let mut y = c.y;
        let notes = self
            .spec
            .warn
            .iter()
            .map(|l| (format!("! {l}"), Role::Warn));
        let help = self.spec.help.iter().map(|l| (l.clone(), Role::Muted));
        for (line, role) in notes.chain(help) {
            for part in crate::ui::wrap(&line, w.max(1)) {
                if y >= c.bottom() {
                    return;
                }
                put(buf, c.x, y, &chrome::ellipsize(&part, w), w, t.fg(role));
                y += 1;
            }
        }
    }
}

impl TextScreen {
    /// Whether the screen ended with `q` / Ctrl+C (the command stops).
    pub fn quit_pressed(&self) -> bool {
        self.base.quit_key
    }
}

impl Picker for TextScreen {
    type Out = Zeroizing<String>;

    fn handle(&mut self, input: Input, area: Rect) -> Option<Option<Zeroizing<String>>> {
        self.base.area = area;
        let n = clusters(&self.value).len();
        match input {
            Input::CtrlC => return self.base.quit(),
            Input::Esc if self.spec.esc_skip => return Some(Some(Zeroizing::new(String::new()))),
            Input::Esc => return self.base.esc(),
            Input::Enter => return self.submit(),
            Input::Char(c) => {
                self.insert(c);
                self.edited();
            }
            Input::Left => self.cursor = self.cursor.saturating_sub(1),
            Input::Right => self.cursor = (self.cursor + 1).min(n),
            Input::Home => self.cursor = 0,
            Input::End => self.cursor = n,
            Input::Backspace => {
                self.backspace();
                self.edited();
            }
            Input::CtrlU => {
                self.clear();
                self.edited();
            }
            _ => {}
        }
        None
    }

    fn render(&mut self, area: Rect, buf: &mut Buffer) {
        self.base.area = area;
        let title = Title {
            question: &self.spec.question,
            suffix: "[Enter]".into(),
            danger: false,
        };
        let cmd = self.command();
        let keys = self.keys();
        let Some(g) = screen::draw(buf, area, &self.base, &title, &keys, &cmd) else {
            return;
        };
        let b = g.body;
        if b.height == 0 {
            return;
        }
        self.draw_input(buf, Rect { height: 1, ..b });
        if b.height > 2 {
            self.draw_notes(buf, Rect::new(b.x, b.y + 2, b.width, b.height - 2));
        }
    }

    fn screen_id(&self) -> u64 {
        self.base.screen_id()
    }

    fn cancel(&self) -> Cancel {
        self.base.cancel
    }
}
