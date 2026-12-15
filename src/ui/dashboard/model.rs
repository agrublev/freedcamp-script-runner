//! The data a [`super::Dashboard`] shows: groups of entries, the header
//! context and the words used in pane titles.

use crate::ui::chrome::Status;
use crate::ui::theme::Role;

/// Keys that are never per-item hotkeys (they have a fixed meaning).
pub const RESERVED: [char; 4] = ['y', 'q', '/', '?'];

/// Whether `c` may be used as a per-item hotkey: not reserved, not a digit,
/// not a space or control character.
pub fn hotkey_allowed(c: char) -> bool {
    !RESERVED.contains(&c) && !c.is_ascii_digit() && !c.is_whitespace() && !c.is_control()
}

/// One selectable row of the right pane.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Entry {
    /// Returned on Enter / hotkey / click.
    pub name: String,
    /// Shown in the list (usually == name).
    pub label: String,
    /// Optional width-2 emoji drawn before the label.
    pub icon: String,
    /// One-line text right of the label (muted).
    pub summary: String,
    /// Wrapped in the detail strip under the list.
    pub detail: String,
    /// `(language, script)` shown under the detail (teal).
    pub code: Option<(String, String)>,
    /// Command shown in the footer and copied with `y` (no `$ `).
    pub command: String,
    /// Per-item shortcut, shown right-aligned as `[x]`.
    pub hotkey: Option<char>,
    /// Right-aligned muted text when there is no hotkey.
    pub meta: String,
}

impl Entry {
    /// An entry named and labelled `name`.
    pub fn new(name: impl Into<String>) -> Self {
        let name = name.into();
        Self {
            label: name.clone(),
            name,
            ..Self::default()
        }
    }
    /// Set the one-line summary.
    pub fn summary(mut self, s: impl Into<String>) -> Self {
        self.summary = s.into();
        self
    }
    /// Set the detail text.
    pub fn detail(mut self, s: impl Into<String>) -> Self {
        self.detail = s.into();
        self
    }
    /// Set the footer / copy command.
    pub fn command(mut self, s: impl Into<String>) -> Self {
        self.command = s.into();
        self
    }
    /// Set the hotkey.
    pub fn hotkey(mut self, c: char) -> Self {
        self.hotkey = Some(c);
        self
    }
    /// Set the icon.
    pub fn icon(mut self, s: impl Into<String>) -> Self {
        self.icon = s.into();
        self
    }
    /// Set the right-aligned meta text.
    pub fn meta(mut self, s: impl Into<String>) -> Self {
        self.meta = s.into();
        self
    }
    /// Set the code block.
    pub fn code(mut self, lang: impl Into<String>, script: impl Into<String>) -> Self {
        self.code = Some((lang.into(), script.into()));
        self
    }
}

/// One row of the left pane and its entries.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Group {
    /// Width-1 symbol or width-2 emoji.
    pub icon: String,
    pub title: String,
    pub items: Vec<Entry>,
    /// Icon colour; `None` cycles through the theme's icon tints.
    pub tint: Option<Role>,
    /// Leave this group's entries out of search (e.g. Recent, whose tasks
    /// are also in their own groups).
    pub skip_search: bool,
}

impl Group {
    /// A group with an icon, a title and entries.
    pub fn new(icon: impl Into<String>, title: impl Into<String>, items: Vec<Entry>) -> Self {
        Self {
            icon: icon.into(),
            title: title.into(),
            items,
            tint: None,
            skip_search: false,
        }
    }
}

/// Header content. Third-row spans carry a colour role so they follow the
/// theme's colour level.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Context {
    /// Shown upper-case after `◉ `.
    pub title: String,
    pub version: String,
    pub status: Status,
    /// Project folder name.
    pub project: String,
    /// Project path with home shown as `~`.
    pub path: String,
    /// Row 3: `Tip: …` or `Last run: …`.
    pub third: Vec<(String, Role)>,
}

/// The words of a dashboard: pane titles, footer label and messages.
#[derive(Debug, Clone, PartialEq)]
pub struct Labels {
    /// Left pane title, e.g. `CATEGORIES` (`[1-N]` is appended).
    pub left: String,
    /// Right pane title, e.g. `COMMANDS` (`[→ / Enter]` is appended).
    pub right: String,
    /// Singular word for the compact group row, e.g. `Category`.
    pub group_word: String,
    /// Footer label, e.g. `COMMAND`.
    pub footer: String,
    /// First status-line message.
    pub welcome: String,
    /// Shown in an empty list.
    pub empty: String,
    /// Search-result column headers. An empty `group_col` hides the GROUP
    /// column, an empty `summary_col` hides the SUMMARY header.
    pub name_col: String,
    pub group_col: String,
    pub summary_col: String,
}

impl Default for Labels {
    fn default() -> Self {
        Self {
            left: "GROUPS".into(),
            right: "TASKS".into(),
            group_word: "Group".into(),
            footer: "COMMAND".into(),
            welcome: "Welcome! Press [/] to search, [?] for shortcuts.".into(),
            empty: "Nothing here".into(),
            name_col: "NAME".into(),
            group_col: "GROUP".into(),
            summary_col: "SUMMARY".into(),
        }
    }
}

/// Which pane has the keyboard.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Focus {
    Left,
    Right,
}

/// What the body shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Dashboard,
    Search,
    Help,
}

/// Drop hotkeys that are reserved, digits or already used (first one wins).
pub fn sanitize_hotkeys(groups: &mut [Group]) {
    let mut seen = Vec::new();
    for e in groups.iter_mut().flat_map(|g| g.items.iter_mut()) {
        if let Some(c) = e.hotkey {
            if !hotkey_allowed(c) || seen.contains(&c) {
                e.hotkey = None;
            } else {
                seen.push(c);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reserved_digit_and_duplicate_hotkeys_are_dropped() {
        let mut g = vec![Group::new(
            "x",
            "g",
            vec![
                Entry::new("a").hotkey('a'),
                Entry::new("b").hotkey('a'),
                Entry::new("c").hotkey('y'),
                Entry::new("d").hotkey('3'),
                Entry::new("e").hotkey('?'),
                Entry::new("f").hotkey('F'),
            ],
        )];
        sanitize_hotkeys(&mut g);
        let keys: Vec<_> = g[0].items.iter().map(|e| e.hotkey).collect();
        assert_eq!(keys, [Some('a'), None, None, None, None, Some('F')]);
    }
}
