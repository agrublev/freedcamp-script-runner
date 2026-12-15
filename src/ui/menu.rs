//! The command menu shown by bare `fsr` (was `lib/ui/PluginPicker.js`),
//! drawn as a [`Dashboard`] over command categories (SPEC §5). Enter, a
//! hotkey or a click returns the command name (`"start"`,
//! `"plugin:deployment"` …), exactly as before.

use super::chrome::Status;
use super::clipboard::Copier;
use super::dashboard::{Context, Dashboard, Entry, Group, Labels};
use super::theme::{Role, Theme};
use super::{Input, Picker};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use std::path::Path;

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
    (
        "upgrade",
        "Upgrade all packages except those listed in 'ignore-upgrade'",
    ),
    ("bump", "Bump the version in package.json and beautify it"),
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

/// One built-in command of a category: (name, hotkey, icon).
type Cmd = (&'static str, char, &'static str);

/// The menu categories (SPEC §5): (icon, title, commands). Every icon is a
/// single-codepoint, width-2 emoji.
pub const CATEGORIES: [(&str, &str, &[Cmd]); 3] = [
    (
        "🚀",
        "Run",
        &[
            ("start", 's', "🎬"),
            ("list", 'l', "📋"),
            ("scripts", 'n', "📜"),
        ],
    ),
    (
        "📦",
        "Project",
        &[
            ("upgrade", 'u', "📈"),
            ("bump", 'b', "🔖"),
            ("generate", 'g', "🌱"),
            ("toc", 't', "📑"),
            ("toc-file", 'T', "📄"),
        ],
    ),
    (
        "🔧",
        "Tools",
        &[
            ("encryption", 'e', "🔐"),
            ("doctor", 'd', "🩺"),
            ("plugins", 'p', "🧩"),
            ("completion", 'c', "🐚"),
            ("agents", 'a', "🤖"),
            ("greet", 'h', "👋"),
        ],
    ),
];

/// Icon of the Plugins category and of each plugin item.
pub const PLUGINS_ICON: &str = "🧩";
pub const PLUGIN_ITEM_ICON: &str = "🔌";
/// Icon of an unknown extra command (put in Tools).
pub const OTHER_ICON: &str = "🔧";

/// What the menu header shows about the project.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MenuContext {
    /// Project folder name.
    pub project: String,
    /// Project path with home shown as `~`.
    pub path: String,
    /// fsr version (`CARGO_PKG_VERSION`).
    pub version: String,
    /// `Some((tasks, groups))` when fscripts.md exists.
    pub fscripts: Option<(usize, usize)>,
}

/// `path` with the `home` prefix shown as `~`.
pub fn tilde(path: &Path, home: Option<&Path>) -> String {
    match home.and_then(|h| path.strip_prefix(h).ok()) {
        Some(rest) if rest.as_os_str().is_empty() => "~".into(),
        Some(rest) => format!("~/{}", rest.display()),
        None => path.display().to_string(),
    }
}

/// The command run for a menu item (footer and `y`).
pub fn command_for(name: &str) -> String {
    match name.strip_prefix("plugin:") {
        Some(p) => format!("fsr plugin {p}"),
        None => format!("fsr {name}"),
    }
}

fn entry(it: &MenuItem, hotkey: Option<char>, icon: &str) -> Entry {
    let mut e = Entry::new(it.name.clone())
        .icon(icon)
        .summary(it.message.clone())
        .detail(it.message.clone())
        .command(command_for(&it.name));
    e.hotkey = hotkey;
    e
}

/// Built-in commands into their categories (in table order), `plugin:*`
/// items into Plugins (hidden when empty), anything else into Tools.
pub fn categories(items: &[MenuItem]) -> Vec<Group> {
    let find = |n: &str| items.iter().find(|i| i.name == n);
    let known = |n: &str| CATEGORIES.iter().any(|c| c.2.iter().any(|k| k.0 == n));
    let mut groups: Vec<Group> = CATEGORIES
        .iter()
        .map(|(icon, title, cmds)| {
            let es = cmds
                .iter()
                .filter_map(|(n, k, i)| find(n).map(|it| entry(it, Some(*k), i)))
                .collect();
            Group::new(*icon, *title, es)
        })
        .collect();
    let extra = items.iter().filter(|i| !known(&i.name));
    let (plugins, other): (Vec<&MenuItem>, Vec<&MenuItem>) =
        extra.partition(|i| i.name.starts_with("plugin:"));
    groups[2]
        .items
        .extend(other.into_iter().map(|i| entry(i, None, OTHER_ICON)));
    let plugins: Vec<Entry> = plugins
        .into_iter()
        .map(|i| entry(i, None, PLUGIN_ITEM_ICON))
        .collect();
    groups.push(Group::new(PLUGINS_ICON, "Plugins", plugins));
    groups.retain(|g| !g.items.is_empty());
    groups
}

fn context(ctx: &MenuContext) -> Context {
    let status = match ctx.fscripts {
        Some((t, g)) => Status {
            ok: true,
            text: format!("fscripts.md · {t} tasks · {g} groups"),
        },
        None => Status {
            ok: false,
            text: "no fscripts.md".into(),
        },
    };
    Context {
        title: "fsr script runner".into(),
        version: ctx.version.clone(),
        status,
        project: ctx.project.clone(),
        path: ctx.path.clone(),
        third: vec![
            ("Tip: ".into(), Role::Muted),
            ("fsr run <task>".into(), Role::Accent),
            (" runs a task directly".into(), Role::Muted),
        ],
    }
}

fn labels() -> Labels {
    Labels {
        left: "CATEGORIES".into(),
        right: "COMMANDS".into(),
        group_word: "Category".into(),
        footer: "COMMAND".into(),
        empty: "No commands".into(),
        ..Labels::default()
    }
}

/// The bare `fsr` menu: a thin wrapper over [`Dashboard`].
pub struct Menu {
    dash: Dashboard,
}

impl Menu {
    /// A menu over `items` (built-ins plus extras) for the project in `ctx`.
    /// Uses the detected theme and a copier that copies nothing.
    pub fn new(items: Vec<MenuItem>, ctx: &MenuContext) -> Self {
        Self {
            dash: Dashboard::new(categories(&items), context(ctx), labels()),
        }
    }
    /// Use an explicit theme.
    pub fn with_theme(mut self, t: Theme) -> Self {
        self.dash = self.dash.with_theme(t);
        self
    }
    /// Use `c` for the `y` key.
    pub fn with_copier(mut self, c: Copier) -> Self {
        self.dash = self.dash.with_copier(c);
        self
    }
    /// Use `clock` for status-line times.
    pub fn with_clock(mut self, clock: fn() -> String) -> Self {
        self.dash = self.dash.with_clock(clock);
        self
    }
    /// Start with the command `name` selected (its category on the left,
    /// right pane focused); `None` or an unknown name keeps the default.
    pub fn with_selected(mut self, name: Option<&str>) -> Self {
        if let Some(n) = name {
            self.dash.select_name(n);
        }
        self
    }
    /// The underlying dashboard (state inspection in tests).
    pub fn dashboard(&self) -> &Dashboard {
        &self.dash
    }
}

impl Picker for Menu {
    type Out = String;
    fn handle(&mut self, input: Input, area: Rect) -> Option<Option<String>> {
        self.dash.handle(input, area)
    }
    fn render(&mut self, area: Rect, buf: &mut Buffer) {
        self.dash.render(area, buf);
    }
    fn screen_id(&self) -> u64 {
        self.dash.screen_id()
    }
    fn cancel(&self) -> super::nav::Cancel {
        self.dash.cancel()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn tilde_shortens_home() {
        let h = PathBuf::from("/Users/me");
        assert_eq!(tilde(Path::new("/Users/me/dev/x"), Some(&h)), "~/dev/x");
        assert_eq!(tilde(Path::new("/Users/me"), Some(&h)), "~");
        assert_eq!(tilde(Path::new("/opt/x"), Some(&h)), "/opt/x");
        assert_eq!(tilde(Path::new("/opt/x"), None), "/opt/x");
    }

    #[test]
    fn every_menu_command_has_a_category() {
        let g = categories(&default_items());
        let n: usize = g.iter().map(|g| g.items.len()).sum();
        assert_eq!(n, MENU.len());
        assert_eq!(g.len(), 3, "Plugins hidden when empty");
    }

    #[test]
    fn plugin_and_unknown_extras() {
        let mut items = default_items();
        for n in ["plugin:deployment", "weird"] {
            items.push(MenuItem {
                name: n.into(),
                message: String::new(),
            });
        }
        let g = categories(&items);
        assert_eq!(g[3].title, "Plugins");
        assert_eq!(g[3].items[0].command, "fsr plugin deployment");
        assert_eq!(g[2].items.last().unwrap().name, "weird");
    }
}
