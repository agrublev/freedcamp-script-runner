//! Port of `lib/ui/PluginPicker.js` — the command menu shown by bare `fsr`.

use super::*;

#[derive(Debug, Clone, PartialEq)]
pub struct MenuItem {
    pub name: String,
    pub message: String,
}

/// index.js COMMANDS with `menu: true`, in order (plugins are appended by JS).
pub const MENU: &[(&str, &str)] = &[
    (
        "start",
        "Choose a category then a task to run interactively",
    ),
    ("scripts", "Choose a script from package.json"),
    ("list", "Select any task with text autocompletion"),
    ("run", "Run a specific task by name"),
    (
        "upgrade",
        "Upgrade all packages except those listed in 'ignore-upgrade'",
    ),
    ("bump", "Bump the version in package.json and beautify it"),
    ("run-s", "Run a set of tasks sequentially"),
    ("run-p", "Run tasks in parallel"),
    (
        "encryption",
        "Encrypt or decrypt secret files interactively",
    ),
    (
        "generate",
        "Generate a sample fscripts.md from package.json",
    ),
    ("toc", "Regenerate the Table of Contents in fscripts.md"),
    (
        "toc-file",
        "Pick a markdown file and generate its Table of Contents",
    ),
    ("doctor", "Run diagnostics and check system health"),
    (
        "plugins",
        "List all installed plugins (built-in and npm fscr-plugin-*)",
    ),
    ("completion", "Manage shell tab completions"),
    (
        "agents",
        "Let AI agents (Claude Code, Codex, Grok…) read fscripts.md",
    ),
    (
        "greet",
        "Install a shell greeting that reminds you to run fsr when fscripts.md is present",
    ),
];

pub fn default_items() -> Vec<MenuItem> {
    MENU.iter()
        .map(|(n, m)| MenuItem {
            name: n.to_string(),
            message: m.to_string(),
        })
        .collect()
}

const HEADER_BG: u32 = 0x233866;

pub struct Menu {
    pub items: Vec<MenuItem>,
    pub query: String,
    /// Position inside the filtered list.
    pub idx: usize,
    scroll: usize,
}

/// Last `max` display columns of `s` (keeps the cursor end of a long query).
fn tail(s: &str, max: usize) -> String {
    let mut w = 0;
    let mut out: Vec<char> = Vec::new();
    for c in s.chars().rev() {
        let cw = UnicodeWidthChar::width(c).unwrap_or(0);
        if w + cw > max {
            break;
        }
        w += cw;
        out.push(c);
    }
    out.iter().rev().collect()
}

impl Menu {
    pub fn new(items: Vec<MenuItem>) -> Self {
        Menu {
            items,
            query: String::new(),
            idx: 0,
            scroll: 0,
        }
    }
    /// Indices into `items` that match the query (all of them when empty).
    pub fn filtered(&self) -> Vec<usize> {
        if self.query.is_empty() {
            return (0..self.items.len()).collect();
        }
        let (exact, fuzzy) = super::fuzzy::rank(
            &self.query,
            self.items
                .iter()
                .map(|i| (i.name.as_str(), i.message.as_str())),
        );
        exact.into_iter().chain(fuzzy).collect()
    }
    fn selected(&self) -> Option<usize> {
        self.filtered().get(self.idx).copied()
    }
    fn reset_selection(&mut self) {
        self.idx = 0;
        self.scroll = 0;
    }
    fn step(&mut self, forward: bool) {
        let n = self.filtered().len();
        if n > 0 {
            self.idx = if forward {
                (self.idx + 1) % n
            } else {
                (self.idx + n - 1) % n
            };
        }
    }
    fn complete(&mut self) {
        let Some(sel) = self.selected() else { return };
        self.query = self.items[sel].name.clone();
        self.idx = self.filtered().iter().position(|&i| i == sel).unwrap_or(0);
    }
    fn click(&self, row: u16, area: Rect) -> Option<String> {
        let (_, ly, lh) = Self::geometry(area);
        if row < ly || row >= ly + lh {
            return None;
        }
        let cr = (row - ly) as usize + self.scroll;
        let filtered = self.filtered();
        let lay = self.layout(&filtered, Self::box_width(area.width));
        let (p, _) = lay
            .iter()
            .enumerate()
            .find(|(_, (t, r))| cr >= *t && cr < t + r.len())?;
        Some(self.items[filtered[p]].name.clone())
    }
    fn box_width(cols: u16) -> u16 {
        // colWidth * 2 + 4 with colWidth = floor(cols / 2) - 6
        ((cols / 2) as i32 - 6).max(0) as u16 * 2 + 4
    }
    /// Rows for one bordered item box.
    fn item_rows(&self, i: usize, sel: bool, w: u16) -> Vec<Row> {
        let it = &self.items[i];
        let (tl, tr, bl, br, h, v) = if sel {
            ('╭', '╮', '╰', '╯', '─', '│')
        } else {
            ('┌', '┐', '└', '┘', '─', '│')
        };
        let bs = Style::new().fg(if sel { rgb(0x9F76FB) } else { rgb(0x202E44) });
        let inner = w.saturating_sub(4) as usize;
        let name = clip(&it.name, inner);
        let mx = width(&name) + 2;
        let msg = wrap(&it.message, inner.saturating_sub(mx).max(1));
        let ns = Style::new()
            .fg(if sel { rgb(0xA2ED5F) } else { rgb(0x16CCDB) })
            .add_modifier(Modifier::BOLD);
        let ms = dim().fg(rgb(0xC1C0C4)).add_modifier(Modifier::ITALIC);
        let edge = |l: char, r: char| {
            Row::blank().push(
                0,
                format!(
                    "{l}{}{r}",
                    h.to_string().repeat(w.saturating_sub(2) as usize)
                ),
                bs,
            )
        };
        let mut rows = vec![edge(tl, tr)];
        for (n, line) in msg.iter().enumerate() {
            let mut r = Row::blank().push(0, v.to_string(), bs).push(
                w.saturating_sub(1),
                v.to_string(),
                bs,
            );
            if n == 0 {
                r = r.push(2, &name, ns);
            }
            rows.push(r.push(2 + mx as u16, line, ms));
        }
        rows.push(edge(bl, br));
        rows
    }
    fn geometry(area: Rect) -> (Rect, u16, u16) {
        let c = Rect::new(
            area.x + 2,
            area.y + 1,
            area.width.saturating_sub(4),
            area.height.saturating_sub(2),
        );
        (c, c.y + 4, c.height.saturating_sub(4 + 2))
    }
    fn layout(&self, filtered: &[usize], w: u16) -> Vec<(usize, Vec<Row>)> {
        let mut top = 0;
        filtered
            .iter()
            .enumerate()
            .map(|(p, &i)| {
                let r = self.item_rows(i, p == self.idx, w);
                let t = top;
                top += r.len();
                (t, r)
            })
            .collect()
    }
}

impl Picker for Menu {
    type Out = String;

    fn handle(&mut self, input: Input, area: Rect) -> Option<Option<String>> {
        if self.items.is_empty() {
            return Some(None);
        }
        match input {
            Input::Down | Input::ScrollDown => self.step(true),
            Input::Up | Input::ScrollUp => self.step(false),
            Input::Char(c) => {
                self.query.push(c);
                self.reset_selection();
            }
            Input::Backspace => {
                if self.query.pop().is_some() {
                    self.reset_selection();
                }
            }
            Input::Tab => self.complete(),
            Input::Enter => return self.selected().map(|i| Some(self.items[i].name.clone())),
            Input::Esc if !self.query.is_empty() => {
                self.query.clear();
                self.reset_selection();
            }
            Input::Esc | Input::CtrlC => return Some(None),
            Input::Click(row) => return self.click(row, area).map(Some),
            _ => {}
        }
        None
    }

    fn render(&mut self, area: Rect, buf: &mut Buffer) {
        if area.width < 24 || area.height < 10 {
            return;
        }
        let c = frame(area, buf, rgb(0xCECFCF));
        let right = if self.query.is_empty() {
            "Esc: cancel "
        } else {
            "Esc: clear "
        };
        let bg = rgb(HEADER_BG);
        header(buf, c.x, c.y, c.width, 3, "FSR Commands", right, dim(), bg);
        self.draw_query(buf, &c, width(right));
        let div = (area.width as usize).saturating_sub(4).max(20);
        divider(buf, c.x, c.y + 3, c.width, div);
        self.draw_list(area, buf, &c);
        let fy = c.y + c.height - 1;
        divider(buf, c.x, fy - 1, c.width, div);
        let mut f = footer();
        f.bg = Some(rgb(0x1A1B1C));
        f.draw(buf, c.x, fy, c.width);
    }
}

fn footer() -> Row {
    let key = Style::new().fg(YELLOW_BRIGHT);
    gap_row(&[
        ("↑↓ navigate ", dim()),
        (
            "↵",
            Style::new().fg(GREEN_BRIGHT).add_modifier(Modifier::BOLD),
        ),
        (" select ", dim()),
        ("type", key),
        (" filter ", dim()),
        ("⇥", key),
        (" complete ", dim()),
        ("mouse", key),
        (" click", dim()),
    ])
}

impl Menu {
    /// Ghost completion: the rest of the selected name when it starts with
    /// the query (case-insensitive).
    fn ghost(&self) -> String {
        let Some(sel) = self.selected() else {
            return String::new();
        };
        let name = &self.items[sel].name;
        let n = self.query.chars().count();
        let prefix: String = name.chars().take(n).collect();
        if prefix.to_lowercase() == self.query.to_lowercase() {
            name.chars().skip(n).collect()
        } else {
            String::new()
        }
    }
    /// `› query█ghost` on the header title row, clipped before the right text.
    fn draw_query(&self, buf: &mut Buffer, c: &Rect, right_w: usize) {
        if self.query.is_empty() {
            return;
        }
        let bg = rgb(HEADER_BG);
        let lw = width("\u{a0} \u{e0b1} FSR Commands");
        let mut room = (c.width as usize).saturating_sub(lw + right_w + 1);
        let mut x = c.x + lw as u16;
        let ghost = self.ghost();
        let parts = [
            ("  › ".to_string(), Style::new().fg(rgb(0xFFFFFF)).bg(bg)),
            (
                tail(&self.query, room.saturating_sub(5)),
                Style::new().fg(rgb(0xFFFFFF)).bg(bg),
            ),
            ("█".to_string(), Style::new().fg(CYAN).bg(bg)),
            (ghost, dim().fg(GRAY).bg(bg)),
        ];
        for (text, style) in parts {
            let text = clip(&text, room);
            buf.set_string(x, c.y + 1, &text, style);
            let w = width(&text);
            x += w as u16;
            room -= w;
        }
    }
    fn draw_list(&mut self, area: Rect, buf: &mut Buffer, c: &Rect) {
        let (_, ly, lh) = Self::geometry(area);
        let filtered = self.filtered();
        if filtered.is_empty() {
            self.scroll = 0;
            let msg = " no matches ";
            let x = c.x + (c.width.saturating_sub(width(msg) as u16)) / 2;
            buf.set_string(x, ly, msg, dim().fg(Color::Red));
            return;
        }
        let w = Self::box_width(area.width).min(c.width);
        let lay = self.layout(&filtered, w);
        if let Some((t, r)) = lay.get(self.idx) {
            self.scroll = scroll_into_view(self.scroll, *t, r.len(), lh as usize);
        }
        let mut y = 0;
        for (_, rows) in &lay {
            for r in rows {
                if y >= self.scroll && y < self.scroll + lh as usize {
                    r.draw(buf, c.x, ly + (y - self.scroll) as u16, w);
                }
                y += 1;
            }
        }
    }
}
