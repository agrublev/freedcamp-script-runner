//! The alexa-style two-pane dashboard (SPEC §1–§3): groups on the left,
//! entries on the right, a detail strip, shortcut bar, status line and
//! command footer, plus search mode and the help viewer. The bare `fsr`
//! menu and the task picker are two data sets fed to it.
//!
//! State changes go through [`Picker::handle`]; [`Picker::render`] draws
//! with an explicit [`Theme`], so everything is testable with `TestBackend`.

mod geometry;
mod help;
mod keys;
mod model;
mod render;
mod search;

pub use geometry::{
    COMPACT_W, Geo, Pane, RowKind, compute as compute_geo, contains, is_compact, item_at, list_rows,
};
pub use help::HelpLine;
pub use keys::{KeyHelp, bar_of, dashboard_keys, help_bar, search_keys};
pub use model::{
    Context, Entry, Focus, Group, Labels, Mode, RESERVED, hotkey_allowed, sanitize_hotkeys,
};
pub(crate) use search::icon2;

use super::chrome::{self, Severity, StatusMsg};
use super::clipboard::Copier;
use super::nav::Cancel;
use super::theme::Theme;
use super::{Input, Picker};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;

/// Status line while searching from the dashboard.
pub(crate) const SEARCH_HINT: &str = "Search: type to filter · Tab completes · Esc leaves search";

/// Search-mode state.
#[derive(Debug, Clone, Default)]
struct Search {
    query: String,
    /// Position in the match list.
    sel: usize,
    off: usize,
}

/// The reusable two-pane picker. Returns the chosen entry's `name`.
pub struct Dashboard {
    groups: Vec<Group>,
    ctx: Context,
    labels: Labels,
    theme: Theme,
    copier: Copier,
    clock: fn() -> String,
    focus: Focus,
    group: usize,
    /// Selected entry per group.
    item: Vec<usize>,
    left_off: usize,
    right_off: usize,
    mode: Mode,
    search: Search,
    help_off: usize,
    search_only: bool,
    /// Opened from the menu: Esc goes back (bar and help say so).
    back: bool,
    /// How the picker was cancelled (set when `handle` returns `Some(None)`).
    cancel: Cancel,
    status: StatusMsg,
    /// Area of the last render / handle (drives `screen_id`).
    area: Rect,
}

fn local_time() -> String {
    chrono::Local::now().format("%H:%M:%S").to_string()
}

impl Dashboard {
    /// A dashboard over `groups`. Reserved, digit and duplicate hotkeys are
    /// dropped. Defaults: detected theme, a copier that copies nothing (wire
    /// the real one with [`Dashboard::with_copier`]), the local clock.
    pub fn new(mut groups: Vec<Group>, ctx: Context, labels: Labels) -> Self {
        sanitize_hotkeys(&mut groups);
        let n = groups.len();
        let first = groups.iter().position(|g| !g.items.is_empty()).unwrap_or(0);
        let welcome = labels.welcome.clone();
        let mut d = Self {
            groups,
            ctx,
            labels,
            theme: Theme::detect(),
            copier: Box::new(|_| false),
            clock: local_time,
            focus: Focus::Right,
            group: first,
            item: vec![0; n],
            left_off: 0,
            right_off: 0,
            mode: Mode::Dashboard,
            search: Search::default(),
            help_off: 0,
            search_only: false,
            back: false,
            cancel: Cancel::Quit,
            status: StatusMsg::default(),
            area: Rect::default(),
        };
        d.set_status(welcome, Severity::Info);
        d
    }

    /// Use an explicit theme (tests, previews).
    pub fn with_theme(mut self, theme: Theme) -> Self {
        self.theme = theme;
        self
    }

    /// Use `copier` for the `y` key.
    pub fn with_copier(mut self, copier: Copier) -> Self {
        self.copier = copier;
        self
    }

    /// Use `clock` for status-line times (re-stamps the current message).
    pub fn with_clock(mut self, clock: fn() -> String) -> Self {
        self.clock = clock;
        self.status.time = clock();
        self
    }

    /// Start in search mode and stay there (Esc cancels the picker).
    pub fn search_only(mut self) -> Self {
        self.search_only = true;
        self.mode = Mode::Search;
        self
    }

    /// Opened from the menu: the bar and help show `[Esc] Back` (Esc itself
    /// always reports [`Cancel::Back`]; the caller decides what that means).
    pub fn with_back(mut self, back: bool) -> Self {
        self.back = back;
        self
    }

    /// Select the entry named `name` (its group on the left, the entry on
    /// the right, right pane focused). Unknown names change nothing.
    pub fn select_name(&mut self, name: &str) -> bool {
        let hit = self
            .groups
            .iter()
            .enumerate()
            .find_map(|(g, gr)| gr.items.iter().position(|e| e.name == name).map(|i| (g, i)));
        let Some((g, i)) = hit else {
            return false;
        };
        self.group = g;
        self.item[g] = i;
        self.right_off = 0;
        self.focus = Focus::Right;
        true
    }

    /// How the picker was last cancelled.
    pub fn cancel(&self) -> Cancel {
        self.cancel
    }

    /// End the picker with nothing chosen, cancelled `how`.
    fn cancel_with(&mut self, how: Cancel) -> Option<Option<String>> {
        self.cancel = how;
        Some(None)
    }

    /// The groups shown (after hotkey sanitizing).
    pub fn groups(&self) -> &[Group] {
        &self.groups
    }
    /// Which pane has the keyboard.
    pub fn focus(&self) -> Focus {
        self.focus
    }
    /// Index of the selected group.
    pub fn group(&self) -> usize {
        self.group
    }
    /// The current mode.
    pub fn mode(&self) -> Mode {
        self.mode
    }
    /// The status-line message.
    pub fn status(&self) -> &StatusMsg {
        &self.status
    }
    /// The search query.
    pub fn query(&self) -> &str {
        &self.search.query
    }
    /// The theme in use.
    pub fn theme(&self) -> Theme {
        self.theme
    }

    /// The selected entry: the search selection in search mode, else the
    /// selected entry of the selected group.
    pub fn selected(&self) -> Option<&Entry> {
        if self.mode == Mode::Search {
            let (g, i) = *self.matches().get(self.search.sel)?;
            return Some(&self.groups[g].items[i]);
        }
        let g = self.groups.get(self.group)?;
        g.items.get(self.item.get(self.group).copied().unwrap_or(0))
    }

    /// Index of the selected entry inside the selected group.
    pub fn item(&self) -> usize {
        self.item.get(self.group).copied().unwrap_or(0)
    }

    /// Geometry of the current mode at `area` (what render draws).
    pub fn geo(&self, area: Rect) -> Geo {
        geometry::compute(area, self.mode, self.detail_rows(area))
    }

    /// Whether the last seen area gets the single-column layout (false
    /// before the first render / input).
    fn compact(&self) -> bool {
        self.area.width > 0 && is_compact(self.area)
    }

    fn set_status(&mut self, text: impl Into<String>, severity: Severity) {
        self.status = StatusMsg {
            time: (self.clock)(),
            text: text.into(),
            severity,
        };
    }

    fn copy_selected(&mut self) {
        let Some(cmd) = self.selected().map(|e| e.command.clone()) else {
            self.set_status("Nothing to copy", Severity::Warn);
            return;
        };
        if cmd.is_empty() {
            self.set_status("Nothing to copy", Severity::Warn);
        } else if (self.copier)(&cmd) {
            self.set_status(format!("✓ Copied: {cmd}"), Severity::Ok);
        } else {
            self.set_status(format!("✗ Could not copy: {cmd}"), Severity::Err);
        }
    }
}

impl Picker for Dashboard {
    type Out = String;

    fn handle(&mut self, input: Input, area: Rect) -> Option<Option<String>> {
        self.area = area;
        if input == Input::CtrlC {
            return self.cancel_with(Cancel::Quit);
        }
        match self.mode {
            Mode::Help => {
                self.help_key(input, area);
                None
            }
            Mode::Search => self.search_key(input, area),
            Mode::Dashboard => self.dashboard_key(input, area),
        }
    }

    fn render(&mut self, area: Rect, buf: &mut Buffer) {
        self.area = area;
        if chrome::too_small(area) {
            chrome::draw_too_small(buf, area, self.theme);
            return;
        }
        self.draw(area, buf);
    }

    fn screen_id(&self) -> u64 {
        if chrome::too_small(self.area) {
            return 99;
        }
        let mode = match self.mode {
            Mode::Dashboard => 0,
            Mode::Search => 1,
            Mode::Help => 2,
        };
        mode * 2 + u64::from(self.compact())
    }

    fn cancel(&self) -> Cancel {
        self.cancel
    }
}
