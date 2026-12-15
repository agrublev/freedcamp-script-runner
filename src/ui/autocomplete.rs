//! The search list used by `fsr list`, `fsr scripts` and the file pickers
//! (SPEC §1, §3): the dashboard's search mode, always on, over one group.
//! Same frame, header, search row, result columns, shortcut bar, status line
//! and command footer as `fsr start`'s search; typing filters from the first
//! key and Esc cancels.

use super::chrome::Status;
use super::clipboard::Copier;
use super::dashboard::{Context, Dashboard, Entry, Group, Labels};
use super::menu::MenuContext;
use super::theme::{Role, Theme};
use super::{Input, Picker};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;

/// One choice: shown as `label` and `sublabel`, returned as the item.
#[derive(Debug, Clone, PartialEq)]
pub struct AcItem {
    pub label: String,
    pub sublabel: String,
    pub value: String,
    /// Footer / copy command; `None` = the list's command prefix + value.
    pub command: Option<String>,
}

impl AcItem {
    /// From `"name   ~   description"` like startScripts.js.
    pub fn from_opt(opt: &str) -> Self {
        let (label, sublabel) = super::task_picker::parse_opt(opt);
        AcItem {
            value: label.clone(),
            label,
            sublabel,
            command: None,
        }
    }

    /// Set this item's own footer / copy command.
    pub fn with_command(mut self, command: impl Into<String>) -> Self {
        self.command = Some(command.into());
        self
    }
}

/// Everything the search list needs besides its items.
struct Spec {
    title: String,
    noun: String,
    icon: String,
    command_prefix: String,
    footer: String,
    columns: (String, String),
    project: MenuContext,
    theme: Theme,
    copier: Option<Copier>,
    clock: Option<fn() -> String>,
    back: bool,
}

/// The search list picker. Items are given to [`AutoComplete::new`]; the
/// `with_*` builders set the header, columns and footer command before the
/// first key or draw.
pub struct AutoComplete {
    items: Vec<AcItem>,
    spec: Spec,
    dash: Option<Dashboard>,
}

impl AutoComplete {
    /// A search list over `items` titled `title` (shown upper-case in the header).
    pub fn new(items: Vec<AcItem>, title: &str) -> Self {
        let spec = Spec {
            title: title.into(),
            noun: "items".into(),
            icon: "📋".into(),
            command_prefix: String::new(),
            footer: "COMMAND".into(),
            columns: ("NAME".into(), "DESCRIPTION".into()),
            project: MenuContext {
                version: env!("CARGO_PKG_VERSION").into(),
                ..MenuContext::default()
            },
            theme: Theme::detect(),
            copier: None,
            clock: None,
            back: false,
        };
        AutoComplete {
            items,
            spec,
            dash: None,
        }
    }

    /// Footer and copy command: `label` heads the footer (`COMMAND`, `FILE`);
    /// the command of an item is `prefix` followed by its value.
    pub fn with_command(mut self, label: &str, prefix: &str) -> Self {
        self.spec.footer = label.into();
        self.spec.command_prefix = prefix.into();
        self
    }

    /// The icon shown before every result name (📋 tasks, 📜 scripts, 📄 files).
    pub fn with_icon(mut self, icon: &str) -> Self {
        self.spec.icon = icon.into();
        self
    }

    /// Result column headers; an empty `summary` hides that header.
    pub fn with_columns(mut self, name: &str, summary: &str) -> Self {
        self.spec.columns = (name.into(), summary.into());
        self
    }

    /// What the items are called in the header status (`12 tasks`).
    pub fn with_noun(mut self, noun: &str) -> Self {
        self.spec.noun = noun.into();
        self
    }

    /// The project shown in the header.
    pub fn with_project(mut self, project: MenuContext) -> Self {
        self.spec.project = MenuContext {
            fscripts: None,
            ..project
        };
        self
    }

    /// Use an explicit theme (tests, previews).
    pub fn with_theme(mut self, theme: Theme) -> Self {
        self.spec.theme = theme;
        self
    }

    /// Use `copier` for the `y` key (the real clipboard only in production).
    pub fn with_copier(mut self, copier: Copier) -> Self {
        self.spec.copier = Some(copier);
        self
    }

    /// Use `clock` for status-line times.
    pub fn with_clock(mut self, clock: fn() -> String) -> Self {
        self.spec.clock = Some(clock);
        self
    }

    /// Opened from the menu: Esc goes back (bar, help and status say so).
    pub fn with_back(mut self, back: bool) -> Self {
        self.spec.back = back;
        self
    }

    /// The underlying dashboard (built on first use).
    pub fn dashboard(&mut self) -> &Dashboard {
        self.dash()
    }

    fn dash(&mut self) -> &mut Dashboard {
        let (items, spec) = (&self.items, &mut self.spec);
        self.dash.get_or_insert_with(|| build(items, spec))
    }
}

fn build(items: &[AcItem], spec: &mut Spec) -> Dashboard {
    let entries = items
        .iter()
        .map(|i| {
            let first = i.sublabel.lines().next().unwrap_or("");
            Entry::new(&i.value)
                .summary(first)
                .detail(&i.sublabel)
                .command(match &i.command {
                    Some(c) => c.clone(),
                    None => format!("{}{}", spec.command_prefix, i.value),
                })
        })
        .collect();
    let group = Group::new(&spec.icon, &spec.noun, entries);
    let ctx = Context {
        title: spec.title.clone(),
        version: spec.project.version.clone(),
        status: Status {
            ok: true,
            text: format!("{} {}", items.len(), spec.noun),
        },
        project: spec.project.project.clone(),
        path: spec.project.path.clone(),
        third: vec![
            ("Tip: ".into(), Role::Muted),
            (
                "type to filter, Tab completes, Enter chooses".into(),
                Role::Muted,
            ),
        ],
    };
    let labels = Labels {
        footer: spec.footer.clone(),
        welcome: format!(
            "Type to filter · Tab completes · Enter chooses · Esc {}",
            if spec.back { "goes back" } else { "cancels" }
        ),
        name_col: spec.columns.0.clone(),
        group_col: String::new(),
        summary_col: spec.columns.1.clone(),
        ..Labels::default()
    };
    let mut d = Dashboard::new(vec![group], ctx, labels)
        .with_theme(spec.theme)
        .search_only()
        .with_back(spec.back);
    if let Some(c) = spec.copier.take() {
        d = d.with_copier(c);
    }
    if let Some(clock) = spec.clock {
        d = d.with_clock(clock);
    }
    d
}

impl Picker for AutoComplete {
    type Out = AcItem;

    fn handle(&mut self, input: Input, area: Rect) -> Option<Option<AcItem>> {
        let out = self.dash().handle(input, area)?;
        Some(out.and_then(|name| self.items.iter().find(|i| i.value == name).cloned()))
    }

    fn render(&mut self, area: Rect, buf: &mut Buffer) {
        self.dash().render(area, buf);
    }

    fn screen_id(&self) -> u64 {
        self.dash.as_ref().map_or(0, |d| d.screen_id())
    }

    fn cancel(&self) -> super::nav::Cancel {
        self.dash
            .as_ref()
            .map_or_else(Default::default, |d| d.cancel())
    }
}
