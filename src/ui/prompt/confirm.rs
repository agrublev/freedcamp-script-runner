//! The confirm screen: optional detail lines (scrollable), then a
//! `▸ [y] Yes     [n] No` button row.

use super::App;
use super::screen::{self, Base, Title, key};
use crate::ui::chrome::{self, pad, put, width};
use crate::ui::dashboard::{KeyHelp, contains};
use crate::ui::theme::Role;
use crate::ui::{Input, Picker, nav::Cancel};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;

/// Columns between the two buttons.
const BUTTON_GAP: u16 = 5;

/// A yes/no question.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Confirm {
    pub question: String,
    /// Preselected answer (always `false` when [`Confirm::danger`]).
    pub default: bool,
    /// Context lines shown above the buttons (wrapped, scrollable).
    pub detail: Vec<String>,
    /// Red title with a `!` marker; the default becomes No.
    pub danger: bool,
    /// Esc answers No (`[Esc] No`) instead of cancelling.
    pub esc_no: bool,
    /// Footer commands while Yes / No is highlighted (`None` = app command).
    pub yes_command: Option<String>,
    pub no_command: Option<String>,
}

impl Confirm {
    /// A question with default Yes and no detail.
    pub fn new(question: impl Into<String>) -> Self {
        Self {
            question: question.into(),
            default: true,
            detail: Vec::new(),
            danger: false,
            esc_no: false,
            yes_command: None,
            no_command: None,
        }
    }
    /// Set the preselected answer.
    pub fn default(mut self, yes: bool) -> Self {
        self.default = yes;
        self
    }
    /// Set the detail lines.
    pub fn detail<S: Into<String>>(mut self, lines: impl IntoIterator<Item = S>) -> Self {
        self.detail = lines.into_iter().map(Into::into).collect();
        self
    }
    /// Mark the question dangerous (default No).
    pub fn danger(mut self, on: bool) -> Self {
        self.danger = on;
        self
    }
    /// Esc answers No.
    pub fn esc_no(mut self) -> Self {
        self.esc_no = true;
        self
    }
    /// Footer commands for Yes / No.
    pub fn commands(mut self, yes: Option<String>, no: Option<String>) -> Self {
        self.yes_command = yes;
        self.no_command = no;
        self
    }
}

/// The confirm screen. Returns the answer.
#[derive(Debug, Clone)]
pub struct ConfirmScreen {
    base: Base,
    spec: Confirm,
    yes: bool,
    scroll: usize,
}

impl ConfirmScreen {
    /// The screen for `spec`; the default button is highlighted.
    pub fn new(app: App, spec: Confirm) -> Self {
        let yes = spec.default && !spec.danger;
        Self {
            base: Base::new(app, "Press y or n (Enter answers the highlighted button)."),
            spec,
            yes,
            scroll: 0,
        }
    }

    /// Whether Yes is highlighted.
    pub fn highlighted_yes(&self) -> bool {
        self.yes
    }
    /// First detail row shown.
    pub fn scroll(&self) -> usize {
        self.scroll
    }
    /// The status-line message.
    pub fn status(&self) -> &chrome::StatusMsg {
        &self.base.status
    }

    /// The key table (shortcut bar and behaviour).
    /// `[↑↓] Scroll` is listed only while the details do not fit the last
    /// area seen (so the bar never shows a key that does nothing).
    pub fn keys(&self) -> Vec<KeyHelp> {
        let mut v = self.answer_keys();
        if self.overflows(self.base.area) {
            v.insert(4, key("↑↓", "Scroll", "Scroll the details (PgUp/PgDn too)"));
        }
        v
    }

    fn answer_keys(&self) -> Vec<KeyHelp> {
        vec![
            key("y", "Yes", "Answer Yes"),
            key("n", "No", "Answer No"),
            key("Enter", "Answer", "Answer the highlighted button"),
            key("←→", "Switch", "Highlight the other button (Tab too)"),
            self.base.esc_key(self.spec.esc_no.then_some("No")),
            key("q", "Quit", "Quit (Ctrl+C too)"),
        ]
    }

    /// Whether the details need scrolling at `area`.
    pub fn overflows(&self, area: Rect) -> bool {
        if self.spec.detail.is_empty() || chrome::too_small(area) {
            return false;
        }
        let body = screen::geo(area, &self.answer_keys(), &self.title()).body;
        let (detail, _) = self.regions(body);
        let total = self.lines(body.width.saturating_sub(2) as usize).len();
        total > detail.height as usize
    }

    /// The footer command for the highlighted button.
    pub fn command(&self) -> String {
        let c = if self.yes {
            &self.spec.yes_command
        } else {
            &self.spec.no_command
        };
        c.clone().unwrap_or_else(|| self.base.app.command.clone())
    }

    fn lines(&self, w: usize) -> Vec<String> {
        self.spec
            .detail
            .iter()
            .flat_map(|l| crate::ui::wrap(l, w.max(1)))
            .collect()
    }

    /// (detail rows, button row) inside `body`.
    pub fn regions(&self, body: Rect) -> (Rect, Rect) {
        let total = self.lines(body.width.saturating_sub(2) as usize).len() as u16;
        let h = if total == 0 || body.height < 3 {
            0
        } else {
            total.min(body.height - 2)
        };
        let by = body.y + h + u16::from(h > 0);
        let detail = Rect::new(body.x, body.y, body.width, h);
        let buttons = Rect::new(body.x, by, body.width, body.height.min(1));
        (detail, buttons)
    }

    /// Column ranges `[start, end)` of the Yes and No buttons on `row`.
    pub fn buttons(row: Rect) -> [(u16, u16); 2] {
        let c = pad(row);
        let yes_w = width("▸ [y] Yes") as u16;
        let no_x = c.x + yes_w + BUTTON_GAP;
        [(c.x, c.x + yes_w), (no_x, no_x + width("▸ [n] No") as u16)]
    }

    fn scroll_by(&mut self, d: isize, area: Rect) {
        let body = screen::geo(area, &self.keys(), &self.title()).body;
        let (detail, _) = self.regions(body);
        let total = self.lines(body.width.saturating_sub(2) as usize).len();
        let max = screen::max_detail_off(total, detail.height as usize);
        self.scroll = (self.scroll as isize + d).clamp(0, max as isize) as usize;
    }

    fn char_key(&mut self, c: char) -> Option<Option<bool>> {
        match c {
            'y' | 'Y' => Some(Some(true)),
            'n' | 'N' => Some(Some(false)),
            'q' => self.base.quit(),
            _ => {
                self.base.no_shortcut(c);
                None
            }
        }
    }

    fn click(&mut self, col: u16, row: u16, area: Rect) -> Option<Option<bool>> {
        if chrome::too_small(area) {
            return None;
        }
        let (_, b) = self.regions(screen::geo(area, &self.keys(), &self.title()).body);
        if !contains(b, col, row) {
            return None;
        }
        let [y, n] = Self::buttons(b);
        if col >= y.0 && col < y.1 {
            return Some(Some(true));
        }
        if col >= n.0 && col < n.1 {
            return Some(Some(false));
        }
        None
    }

    fn draw_detail(&mut self, buf: &mut Buffer, r: Rect) {
        let t = self.base.theme();
        let c = pad(r);
        let lines = self.lines(c.width as usize);
        let (start, rows, up, down) =
            screen::detail_view(lines.len(), c.height as usize, self.scroll);
        self.scroll = start;
        let mut y = r.y;
        if up {
            chrome::draw_scroll_marker(buf, Rect { y, height: 1, ..r }, true, start, t);
            y += 1;
        }
        for line in &lines[start..start + rows] {
            put(buf, c.x, y, line, c.width as usize, t.fg(Role::Body));
            y += 1;
        }
        if down {
            let n = lines.len() - start - rows;
            chrome::draw_scroll_marker(buf, Rect { y, height: 1, ..r }, false, n, t);
        }
    }

    fn draw_buttons(&self, buf: &mut Buffer, row: Rect) {
        let t = self.base.theme();
        let c = pad(row);
        if c.height == 0 {
            return;
        }
        let yes_role = if self.spec.danger {
            Role::Err
        } else {
            Role::Text
        };
        let parts = [(true, "y", "Yes", yes_role), (false, "n", "No", Role::Text)];
        for ((x0, x1), (is_yes, k, label, role)) in Self::buttons(row).into_iter().zip(parts) {
            let hi = is_yes == self.yes;
            let seg = Rect::new(x0, c.y, x1.saturating_sub(x0), 1).intersection(c);
            if hi {
                buf.set_style(seg, t.selected());
            }
            let ptr = if hi { "▸ " } else { "  " };
            let end = c.right();
            let mut x = put(
                buf,
                x0,
                c.y,
                ptr,
                end.saturating_sub(x0) as usize,
                t.fg(Role::Accent),
            );
            x = put(
                buf,
                x,
                c.y,
                &format!("[{k}]"),
                end.saturating_sub(x) as usize,
                t.fg(Role::Accent),
            );
            let st = if hi { t.bold(role) } else { t.fg(role) };
            put(
                buf,
                x,
                c.y,
                &format!(" {label}"),
                end.saturating_sub(x) as usize,
                st,
            );
            if hi {
                flatten(buf, seg, t);
            }
        }
    }
}

/// [`chrome::flatten_band`] for a part of a row: at 16 colours and without
/// colour the REVERSED button must be one solid block.
fn flatten(buf: &mut Buffer, seg: Rect, t: crate::ui::theme::Theme) {
    use crate::ui::theme::ColorLevel;
    if matches!(t.level, ColorLevel::Ansi256 | ColorLevel::TrueColor) {
        return;
    }
    let seg = seg.intersection(buf.area);
    for y in seg.top()..seg.bottom() {
        for x in seg.left()..seg.right() {
            if let Some(cell) = buf.cell_mut((x, y)) {
                cell.fg = ratatui::style::Color::Reset;
                cell.bg = ratatui::style::Color::Reset;
            }
        }
    }
}

impl ConfirmScreen {
    fn title(&self) -> Title<'_> {
        Title {
            question: &self.spec.question,
            suffix: "[y / n]".into(),
            danger: self.spec.danger,
        }
    }

    /// Whether the screen ended with `q` / Ctrl+C (the command stops).
    pub fn quit_pressed(&self) -> bool {
        self.base.quit_key
    }
}

impl Picker for ConfirmScreen {
    type Out = bool;

    fn handle(&mut self, input: Input, area: Rect) -> Option<Option<bool>> {
        self.base.area = area;
        let page = (screen::geo(area, &self.keys(), &self.title()).body.height as isize - 3).max(1);
        match input {
            Input::CtrlC => return self.base.quit(),
            Input::Esc if self.spec.esc_no => return Some(Some(false)),
            Input::Esc => return self.base.esc(),
            Input::Left | Input::Right | Input::Tab => self.yes = !self.yes,
            Input::Enter => return Some(Some(self.yes)),
            Input::Up | Input::ScrollUp => self.scroll_by(-1, area),
            Input::Down | Input::ScrollDown => self.scroll_by(1, area),
            Input::PageUp => self.scroll_by(-page, area),
            Input::PageDown => self.scroll_by(page, area),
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
        let (detail, buttons) = self.regions(g.body);
        if detail.height > 0 {
            self.draw_detail(buf, detail);
        }
        self.draw_buttons(buf, buttons);
    }

    fn screen_id(&self) -> u64 {
        self.base.screen_id()
    }

    fn cancel(&self) -> Cancel {
        self.base.cancel
    }
}
