//! Colour roles for the pickers (alexa palette) and the colour-level
//! detection that maps them onto what the terminal can show.
//!
//! Render code never reads the environment: it takes a [`Theme`] explicitly,
//! so tests can render any level side by side. [`Theme::detect`] reads the
//! process environment once.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use std::sync::OnceLock;

/// How many colours the terminal can show.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColorLevel {
    /// `NO_COLOR` / `TERM=dumb`: no foreground or background colour at all.
    None,
    /// The 16 named ANSI colours.
    Ansi16,
    /// The xterm 256-colour palette.
    Ansi256,
    /// 24-bit RGB.
    TrueColor,
}

/// A colour role of the palette (SPEC §4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Accent,
    AccentSoft,
    Text,
    Body,
    Muted,
    Border,
    Band,
    Ok,
    Warn,
    Err,
    Teal,
    Purple,
    Pink,
    Orange,
}

/// Every role, for exhaustive tests.
pub const ROLES: [Role; 14] = [
    Role::Accent,
    Role::AccentSoft,
    Role::Text,
    Role::Body,
    Role::Muted,
    Role::Border,
    Role::Band,
    Role::Ok,
    Role::Warn,
    Role::Err,
    Role::Teal,
    Role::Purple,
    Role::Pink,
    Role::Orange,
];

/// Tints cycled over group icons so the left pane is colourful.
pub const ICON_TINTS: [Role; 6] = [
    Role::Accent,
    Role::Purple,
    Role::Pink,
    Role::Orange,
    Role::Ok,
    Role::Teal,
];

/// The truecolor value of a role (`0xRRGGBB`). The only hex literals in `src/ui/`.
pub const fn hex(role: Role) -> u32 {
    match role {
        Role::Accent => 0x00CAFF,
        Role::AccentSoft => 0x38BDF8,
        Role::Text => 0xF1F5F9,
        Role::Body => 0x94A3B8,
        Role::Muted => 0x64748B,
        Role::Border => 0x334155,
        Role::Band => 0x1E293B,
        Role::Ok => 0x34D399,
        Role::Warn => 0xFBBF24,
        Role::Err => 0xF87171,
        Role::Teal => 0x2DD4BF,
        Role::Purple => 0xA78BFA,
        Role::Pink => 0xF472B6,
        Role::Orange => 0xFB923C,
    }
}

/// The named colour used for a role at [`ColorLevel::Ansi16`]. `Band` has
/// none: selection uses REVERSED there.
const fn ansi16(role: Role) -> Option<Color> {
    Some(match role {
        Role::Accent => Color::LightCyan,
        Role::AccentSoft => Color::Cyan,
        Role::Text => Color::White,
        Role::Body => Color::Gray,
        Role::Muted | Role::Border => Color::DarkGray,
        Role::Band => return None,
        Role::Ok => Color::LightGreen,
        Role::Warn => Color::LightYellow,
        Role::Err => Color::LightRed,
        Role::Teal => Color::Cyan,
        Role::Purple => Color::LightMagenta,
        Role::Pink => Color::Magenta,
        Role::Orange => Color::Yellow,
    })
}

const CUBE: [u8; 6] = [0, 95, 135, 175, 215, 255];

fn dist2(a: (u8, u8, u8), b: (u8, u8, u8)) -> u32 {
    let d = |x: u8, y: u8| (i32::from(x) - i32::from(y)).unsigned_abs().pow(2);
    d(a.0, b.0) + d(a.1, b.1) + d(a.2, b.2)
}

fn nearest_cube_level(v: u8) -> usize {
    (0..CUBE.len())
        .min_by_key(|&i| (i32::from(CUBE[i]) - i32::from(v)).unsigned_abs())
        .unwrap_or(0)
}

/// Nearest xterm-256 index (colour cube 16–231 or grey ramp 232–255).
pub fn nearest_256(rgb: u32) -> u8 {
    let c = ((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8);
    let (r, g, b) = (
        nearest_cube_level(c.0),
        nearest_cube_level(c.1),
        nearest_cube_level(c.2),
    );
    let cube_idx = 16 + 36 * r + 6 * g + b;
    let cube_d = dist2(c, (CUBE[r], CUBE[g], CUBE[b]));
    let (gray_i, gray_d) = (0..24u8)
        .map(|i| (i, dist2(c, (8 + 10 * i, 8 + 10 * i, 8 + 10 * i))))
        .min_by_key(|&(_, d)| d)
        .unwrap_or((0, u32::MAX));
    if gray_d < cube_d {
        232 + gray_i
    } else {
        cube_idx as u8
    }
}

fn parse_override(v: &str) -> Option<ColorLevel> {
    match v.trim().to_ascii_lowercase().as_str() {
        "truecolor" | "24bit" => Some(ColorLevel::TrueColor),
        "256" => Some(ColorLevel::Ansi256),
        "16" => Some(ColorLevel::Ansi16),
        "none" => Some(ColorLevel::None),
        _ => None,
    }
}

const TRUECOLOR_PROGRAMS: [&str; 5] = ["iTerm.app", "vscode", "WezTerm", "ghostty", "Hyper"];

fn is_truecolor(get: &dyn Fn(&str) -> Option<String>, term: &str) -> bool {
    let colorterm = get("COLORTERM").unwrap_or_default().to_ascii_lowercase();
    colorterm.contains("truecolor")
        || colorterm.contains("24bit")
        || get("WT_SESSION").is_some()
        || get("TERM_PROGRAM").is_some_and(|p| TRUECOLOR_PROGRAMS.contains(&p.as_str()))
        || ["kitty", "alacritty", "direct"]
            .iter()
            .any(|t| term.contains(t))
}

/// Colour level from an environment lookup (SPEC §4), in precedence order:
/// a valid `FSR_COLOR`, then `NO_COLOR` (any value) / `TERM=dumb`, then the
/// truecolor hints, then `TERM` containing `256color`, else 16 colours.
pub fn detect_level(get: impl Fn(&str) -> Option<String>) -> ColorLevel {
    if let Some(l) = get("FSR_COLOR").as_deref().and_then(parse_override) {
        return l;
    }
    let term = get("TERM").unwrap_or_default();
    if get("NO_COLOR").is_some() || term == "dumb" {
        return ColorLevel::None;
    }
    if is_truecolor(&get, &term) {
        ColorLevel::TrueColor
    } else if term.contains("256color") {
        ColorLevel::Ansi256
    } else {
        ColorLevel::Ansi16
    }
}

/// Palette + colour level. Cheap to copy; pass it to every render function.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Theme {
    pub level: ColorLevel,
}

impl Theme {
    /// A theme for an explicit level (tests, previews).
    pub const fn new(level: ColorLevel) -> Self {
        Self { level }
    }

    /// The process-wide theme, detected from the environment on first use.
    pub fn detect() -> Self {
        static LEVEL: OnceLock<ColorLevel> = OnceLock::new();
        Self::new(*LEVEL.get_or_init(|| detect_level(|k| std::env::var(k).ok())))
    }

    /// Whether any colour is drawn at all.
    pub fn has_color(&self) -> bool {
        self.level != ColorLevel::None
    }

    /// The terminal colour for a role at this level (`None` = no colour).
    pub fn color(&self, role: Role) -> Option<Color> {
        match self.level {
            ColorLevel::None => None,
            ColorLevel::Ansi16 => ansi16(role),
            ColorLevel::Ansi256 => Some(Color::Indexed(nearest_256(hex(role)))),
            ColorLevel::TrueColor => {
                let h = hex(role);
                Some(Color::Rgb((h >> 16) as u8, (h >> 8) as u8, h as u8))
            }
        }
    }

    /// Foreground style for a role.
    pub fn fg(&self, role: Role) -> Style {
        match self.color(role) {
            Some(c) => Style::new().fg(c),
            None => Style::new(),
        }
    }

    /// Bold foreground style for a role.
    pub fn bold(&self, role: Role) -> Style {
        self.fg(role).add_modifier(Modifier::BOLD)
    }

    /// Background of a selected row: the band in truecolor/256 colours,
    /// REVERSED in 16 colours, REVERSED + BOLD without colour.
    pub fn selected(&self) -> Style {
        match self.level {
            ColorLevel::None => Style::new().add_modifier(Modifier::REVERSED | Modifier::BOLD),
            ColorLevel::Ansi16 => Style::new().add_modifier(Modifier::REVERSED),
            _ => self
                .color(Role::Band)
                .map_or(Style::new(), |c| Style::new().bg(c)),
        }
    }

    /// The colour cycled onto the `i`-th group icon.
    pub fn icon_tint(&self, i: usize) -> Style {
        self.fg(ICON_TINTS[i % ICON_TINTS.len()])
    }

    /// `st` with every colour removed when this theme has none.
    pub fn apply(&self, st: Style) -> Style {
        if self.has_color() {
            st
        } else {
            strip_style(st)
        }
    }

    /// Remove every colour from `area` of `buf` when this theme has none
    /// (a safety net after drawing with foreign styles).
    pub fn strip_buffer(&self, buf: &mut Buffer, area: Rect) {
        if self.has_color() {
            return;
        }
        let area = area.intersection(buf.area);
        for y in area.top()..area.bottom() {
            for x in area.left()..area.right() {
                if let Some(c) = buf.cell_mut((x, y)) {
                    c.fg = Color::Reset;
                    c.bg = Color::Reset;
                }
            }
        }
    }
}

/// `st` without foreground, background or underline colour.
pub fn strip_style(mut st: Style) -> Style {
    st.fg = None;
    st.bg = None;
    st.underline_color = None;
    st
}

#[cfg(test)]
#[path = "theme_tests.rs"]
mod tests;
