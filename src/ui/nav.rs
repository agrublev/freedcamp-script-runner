//! Back navigation from the bare `fsr` menu: Esc on a screen (picker or
//! prompt screen) opened from the menu returns to the menu instead of quitting.
//!
//! `main` runs one *pass* (menu → command) and only learns afterwards how
//! the pass's last picker ended, so this small state is process-wide. It is
//! the only UI global: [`Nav`] holds the logic (unit-tested), the free
//! functions wrap one shared instance.
//!
//! * `begin_pass` (start of every pass) clears the per-pass flags.
//! * `chose` records the command picked in the menu (kept across passes so
//!   the menu reopens with it selected).
//! * `cancelled` records how the last picker / prompt screen ended.
//! * `going_back` = this pass came from the menu and ended with Back.

use std::sync::Mutex;

/// How a picker was cancelled: Esc at the top level of a screen is `Back`,
/// `q` and Ctrl+C are `Quit`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Cancel {
    #[default]
    Quit,
    Back,
}

/// The navigation state of one process.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Nav {
    from_menu: bool,
    cancel: Option<Cancel>,
    last_menu: Option<String>,
    passes: u32,
}

impl Nav {
    /// A fresh state (no pass started).
    pub const fn new() -> Self {
        Self {
            from_menu: false,
            cancel: None,
            last_menu: None,
            passes: 0,
        }
    }
    /// Start a pass: forget the previous pass's menu flag and cancel kind.
    pub fn begin_pass(&mut self) {
        self.from_menu = false;
        self.cancel = None;
        self.passes += 1;
    }
    /// Whether this is the first pass of the process.
    pub fn first_pass(&self) -> bool {
        self.passes <= 1
    }
    /// The menu returned `cmd`: this pass now runs from the menu.
    pub fn chose(&mut self, cmd: &str) {
        self.from_menu = true;
        self.last_menu = Some(cmd.to_string());
    }
    /// Whether this pass's command was chosen in the menu.
    pub fn from_menu(&self) -> bool {
        self.from_menu
    }
    /// Record how the last picker / prompt of this pass was cancelled.
    pub fn cancelled(&mut self, how: Cancel) {
        self.cancel = Some(how);
    }
    /// The menu should be shown again after this pass.
    pub fn going_back(&self) -> bool {
        self.from_menu && self.cancel == Some(Cancel::Back)
    }
    /// The command chosen in the menu last (any pass).
    pub fn last_menu(&self) -> Option<&str> {
        self.last_menu.as_deref()
    }
}

static NAV: Mutex<Nav> = Mutex::new(Nav::new());

fn with<R>(f: impl FnOnce(&mut Nav) -> R) -> R {
    f(&mut NAV.lock().unwrap_or_else(|e| e.into_inner()))
}

/// See [`Nav::begin_pass`].
pub fn begin_pass() {
    with(Nav::begin_pass);
}
/// See [`Nav::first_pass`].
pub fn first_pass() -> bool {
    with(|n| n.first_pass())
}
/// See [`Nav::chose`].
pub fn chose(cmd: &str) {
    with(|n| n.chose(cmd));
}
/// See [`Nav::from_menu`].
pub fn from_menu() -> bool {
    with(|n| n.from_menu())
}
/// See [`Nav::cancelled`].
pub fn cancelled(how: Cancel) {
    with(|n| n.cancelled(how));
}
/// See [`Nav::going_back`].
pub fn going_back() -> bool {
    with(|n| n.going_back())
}
/// See [`Nav::last_menu`].
pub fn last_menu() -> Option<String> {
    with(|n| n.last_menu().map(String::from))
}

/// Run `say` (a "See you soon!" / "Cancelled — …" message) unless a back
/// navigation is about to happen (going back leaves nothing in the
/// scrollback) or a signal ended the picker (the terminal may be gone).
pub fn unless_back(say: impl FnOnce()) {
    if !going_back() && super::interrupted() == 0 {
        say();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn back_only_after_a_menu_choice() {
        let mut n = Nav::new();
        n.begin_pass();
        assert!(n.first_pass());
        n.cancelled(Cancel::Back);
        assert!(!n.going_back(), "Esc on the menu itself quits");
        n.begin_pass();
        n.chose("list");
        assert!(n.from_menu());
        assert!(!n.going_back());
        n.cancelled(Cancel::Quit);
        assert!(!n.going_back(), "q / Ctrl+C quit");
        n.cancelled(Cancel::Back);
        assert!(n.going_back());
    }

    #[test]
    fn begin_pass_resets_flags_but_keeps_the_last_command() {
        let mut n = Nav::new();
        n.begin_pass();
        n.chose("start");
        n.cancelled(Cancel::Back);
        n.begin_pass();
        assert!(!n.first_pass());
        assert!(!n.from_menu());
        assert!(!n.going_back());
        assert_eq!(n.last_menu(), Some("start"));
    }

    #[test]
    fn default_cancel_is_quit() {
        assert_eq!(Cancel::default(), Cancel::Quit);
        assert_eq!(Nav::default(), Nav::new());
    }
}
