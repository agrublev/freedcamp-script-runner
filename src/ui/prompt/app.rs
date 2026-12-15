//! Which "app" is asking: the header context of a prompt screen.

use crate::ui::theme::Theme;

fn local_time() -> String {
    chrono::Local::now().format("%H:%M:%S").to_string()
}

/// The asking command, shown in the header like the dashboards' header
/// (`◉ 🔐 ENCRYPTION · v7.7.12`, project row, tip row) and used for the
/// footer command, the Esc behaviour, the theme and the clock.
#[derive(Debug, Clone)]
pub struct App {
    /// Header title (shown upper-case).
    pub title: String,
    /// Single-codepoint width-2 emoji before the title; empty = none.
    pub icon: &'static str,
    /// Header row 3 after `Tip: `; empty = blank row.
    pub tip: String,
    /// Right side of header row 1 after a green `●`; empty hides it.
    pub status: String,
    /// Esc goes back to the bare `fsr` menu (`[Esc] Back`, `Cancel::Back`).
    pub back: bool,
    /// Bar label of Esc when not [`App::back`] (default `Cancel`).
    pub esc: String,
    /// Footer command when the screen has no better one (`fsr encryption`).
    pub command: String,
    /// Project folder name (header row 2).
    pub project: String,
    /// Project path with home shown as `~`.
    pub path: String,
    /// fsr version shown after the title; empty hides it.
    pub version: String,
    /// Colours used to draw (and for the receipt).
    pub theme: Theme,
    /// Status-line clock (`HH:MM:SS`).
    pub clock: fn() -> String,
    /// Appended to the "needs a terminal" error: what to use instead.
    pub no_tty: String,
}

impl App {
    /// An app titled `title` for the current directory, detected theme,
    /// local clock, command `fsr <title in lower case>`.
    pub fn new(title: impl Into<String>) -> Self {
        let title = title.into();
        let dir = std::env::current_dir().unwrap_or_default();
        let home = std::env::var_os("HOME").map(std::path::PathBuf::from);
        Self {
            command: format!("fsr {}", title.to_lowercase()),
            title,
            icon: "",
            tip: String::new(),
            status: String::new(),
            back: false,
            esc: "Cancel".into(),
            project: dir
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| dir.display().to_string()),
            path: crate::ui::menu::tilde(&dir, home.as_deref()),
            version: env!("CARGO_PKG_VERSION").into(),
            theme: Theme::detect(),
            clock: local_time,
            no_tty: String::new(),
        }
    }

    /// Set the header icon.
    pub fn icon(mut self, icon: &'static str) -> Self {
        self.icon = icon;
        self
    }
    /// Set the tip row.
    pub fn tip(mut self, tip: impl Into<String>) -> Self {
        self.tip = tip.into();
        self
    }
    /// Set the header status text.
    pub fn status(mut self, status: impl Into<String>) -> Self {
        self.status = status.into();
        self
    }
    /// Esc goes back to the menu (pass `nav::from_menu()`).
    pub fn back(mut self, back: bool) -> Self {
        self.back = back;
        self
    }
    /// Bar label of Esc when not going back (`Cancel`, `No`, `Skip` …).
    pub fn esc(mut self, label: impl Into<String>) -> Self {
        self.esc = label.into();
        self
    }
    /// Set the fallback footer command.
    pub fn command(mut self, command: impl Into<String>) -> Self {
        self.command = command.into();
        self
    }
    /// Set the project name and (already `~`-shortened) path.
    pub fn project(mut self, name: impl Into<String>, path: impl Into<String>) -> Self {
        self.project = name.into();
        self.path = path.into();
        self
    }
    /// Set the version shown in the header.
    pub fn version(mut self, version: impl Into<String>) -> Self {
        self.version = version.into();
        self
    }
    /// Use an explicit theme (tests, previews).
    pub fn theme(mut self, theme: Theme) -> Self {
        self.theme = theme;
        self
    }
    /// Use `clock` for status-line times (tests).
    pub fn clock(mut self, clock: fn() -> String) -> Self {
        self.clock = clock;
        self
    }
    /// What the user should use instead when there is no terminal.
    pub fn no_tty(mut self, hint: impl Into<String>) -> Self {
        self.no_tty = hint.into();
        self
    }
}
