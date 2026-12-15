use super::*;
use std::collections::HashMap;

fn level(vars: &[(&str, &str)]) -> ColorLevel {
    let m: HashMap<String, String> = vars
        .iter()
        .map(|(k, v)| ((*k).to_string(), (*v).to_string()))
        .collect();
    detect_level(|k| m.get(k).cloned())
}

#[test]
fn empty_env_is_16_colours() {
    assert_eq!(level(&[]), ColorLevel::Ansi16);
    assert_eq!(level(&[("TERM", "xterm")]), ColorLevel::Ansi16);
}

#[test]
fn no_color_and_dumb_terminal_disable_colour() {
    assert_eq!(level(&[("NO_COLOR", "1")]), ColorLevel::None);
    assert_eq!(level(&[("NO_COLOR", "")]), ColorLevel::None, "any value");
    assert_eq!(level(&[("TERM", "dumb")]), ColorLevel::None);
    // NO_COLOR beats every truecolor / 256 hint
    assert_eq!(
        level(&[
            ("NO_COLOR", "1"),
            ("COLORTERM", "truecolor"),
            ("TERM", "xterm-256color")
        ]),
        ColorLevel::None
    );
}

#[test]
fn fsr_color_overrides_everything() {
    let cases = [
        ("truecolor", ColorLevel::TrueColor),
        ("256", ColorLevel::Ansi256),
        ("16", ColorLevel::Ansi16),
        ("none", ColorLevel::None),
        ("NONE", ColorLevel::None),
    ];
    for (v, want) in cases {
        assert_eq!(level(&[("FSR_COLOR", v), ("NO_COLOR", "1")]), want, "{v}");
        assert_eq!(level(&[("FSR_COLOR", v), ("TERM", "dumb")]), want, "{v}");
        assert_eq!(
            level(&[("FSR_COLOR", v), ("COLORTERM", "truecolor")]),
            want,
            "{v}"
        );
    }
    // an unknown value is ignored
    assert_eq!(
        level(&[("FSR_COLOR", "rainbow"), ("NO_COLOR", "1")]),
        ColorLevel::None
    );
}

#[test]
fn truecolor_hints() {
    let t = ColorLevel::TrueColor;
    assert_eq!(level(&[("COLORTERM", "truecolor")]), t);
    assert_eq!(level(&[("COLORTERM", "24bit")]), t);
    assert_eq!(level(&[("WT_SESSION", "x")]), t);
    for p in ["iTerm.app", "vscode", "WezTerm", "ghostty", "Hyper"] {
        assert_eq!(level(&[("TERM_PROGRAM", p)]), t, "{p}");
    }
    assert_eq!(
        level(&[("TERM_PROGRAM", "Apple_Terminal")]),
        ColorLevel::Ansi16
    );
    for term in ["xterm-kitty", "alacritty", "xterm-direct"] {
        assert_eq!(level(&[("TERM", term)]), t, "{term}");
    }
    // truecolor beats 256color
    assert_eq!(
        level(&[("TERM", "xterm-256color"), ("COLORTERM", "truecolor")]),
        t
    );
}

#[test]
fn term_256color_is_ansi256() {
    assert_eq!(level(&[("TERM", "xterm-256color")]), ColorLevel::Ansi256);
    assert_eq!(level(&[("TERM", "screen-256color")]), ColorLevel::Ansi256);
}

#[test]
fn xterm_256_mapping() {
    assert_eq!(nearest_256(0x000000), 16);
    assert_eq!(nearest_256(0xFFFFFF), 231);
    assert_eq!(nearest_256(0xFF0000), 196);
    assert_eq!(nearest_256(0x808080), 244, "grey ramp");
    assert_eq!(nearest_256(hex(Role::Accent)), 45);
    // every role maps to a distinct-enough index, never the 16 base colours
    for r in ROLES {
        assert!(nearest_256(hex(r)) >= 16, "{r:?}");
    }
}

#[test]
fn colours_per_level() {
    let tc = Theme::new(ColorLevel::TrueColor);
    assert_eq!(tc.color(Role::Accent), Some(Color::Rgb(0x00, 0xCA, 0xFF)));
    assert_eq!(tc.color(Role::Band), Some(Color::Rgb(0x1E, 0x29, 0x3B)));
    let c256 = Theme::new(ColorLevel::Ansi256);
    assert_eq!(c256.color(Role::Accent), Some(Color::Indexed(45)));
    let c16 = Theme::new(ColorLevel::Ansi16);
    assert_eq!(c16.color(Role::Accent), Some(Color::LightCyan));
    assert_eq!(c16.color(Role::Band), None);
    let none = Theme::new(ColorLevel::None);
    for r in ROLES {
        assert_eq!(none.color(r), None);
        assert_eq!(none.fg(r), Style::new());
        assert!(c16.color(r).is_some() || r == Role::Band);
    }
}

#[test]
fn selected_row_style() {
    let band = Theme::new(ColorLevel::TrueColor).selected();
    assert_eq!(band.bg, Some(Color::Rgb(0x1E, 0x29, 0x3B)));
    assert!(!band.add_modifier.contains(Modifier::REVERSED));
    let b256 = Theme::new(ColorLevel::Ansi256).selected();
    assert!(matches!(b256.bg, Some(Color::Indexed(_))));
    let rev = Theme::new(ColorLevel::Ansi16).selected();
    assert_eq!(rev.bg, None);
    assert!(rev.add_modifier.contains(Modifier::REVERSED));
    let none = Theme::new(ColorLevel::None).selected();
    assert_eq!((none.fg, none.bg), (None, None));
    assert!(
        none.add_modifier
            .contains(Modifier::REVERSED | Modifier::BOLD)
    );
}

#[test]
fn stripping_colour() {
    let st = Style::new()
        .fg(Color::Red)
        .bg(Color::Blue)
        .add_modifier(Modifier::BOLD);
    let none = Theme::new(ColorLevel::None);
    let s = none.apply(st);
    assert_eq!((s.fg, s.bg), (None, None));
    assert!(s.add_modifier.contains(Modifier::BOLD));
    assert_eq!(Theme::new(ColorLevel::TrueColor).apply(st), st);
    let mut buf = Buffer::empty(Rect::new(0, 0, 3, 1));
    buf.set_string(0, 0, "abc", st);
    none.strip_buffer(&mut buf, Rect::new(0, 0, 10, 10));
    assert!(
        buf.content
            .iter()
            .all(|c| c.fg == Color::Reset && c.bg == Color::Reset)
    );
}

#[test]
fn icon_tints_cycle() {
    let t = Theme::new(ColorLevel::TrueColor);
    assert_eq!(t.icon_tint(0), t.icon_tint(ICON_TINTS.len()));
    assert_ne!(t.icon_tint(0), t.icon_tint(1));
}

#[test]
fn fsr_color_beats_no_color_and_invalid_falls_back_to_it() {
    // a valid FSR_COLOR wins over NO_COLOR (SPEC §4) ...
    for (v, want) in [
        ("truecolor", ColorLevel::TrueColor),
        ("256", ColorLevel::Ansi256),
        ("16", ColorLevel::Ansi16),
        ("none", ColorLevel::None),
    ] {
        assert_eq!(level(&[("NO_COLOR", "1"), ("FSR_COLOR", v)]), want, "{v}");
        assert_eq!(
            level(&[("NO_COLOR", ""), ("TERM", "dumb"), ("FSR_COLOR", v)]),
            want,
            "{v} beats dumb"
        );
    }
    // ... an invalid one is ignored, so NO_COLOR decides
    assert_eq!(
        level(&[("NO_COLOR", "1"), ("FSR_COLOR", "rainbow")]),
        ColorLevel::None
    );
    assert_eq!(level(&[("FSR_COLOR", "rainbow")]), ColorLevel::Ansi16);
}
