//! Shared helpers for the UI tests: render to a `TestBackend`, text
//! snapshots in `tests/ui_snapshots/v2/` (`UPDATE_SNAPSHOTS=1` rewrites them),
//! the frame-geometry invariant (SPEC §8) and `style_at`.
#![allow(dead_code)]

pub mod dashboard;
pub mod prompt;
#[cfg(unix)]
pub mod pty;

use fsr::ui::Picker;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Style};
use ratatui::{Terminal, backend::TestBackend};
use std::path::PathBuf;
use unicode_width::UnicodeWidthStr;

/// Widths and heights of the layout breakpoints (compact switch at 82, the
/// 30x8 minimum, the strip and bar thresholds ...). Every sweep contains all
/// of them.
pub const SWEEP_W: [u16; 13] = [29, 30, 31, 59, 60, 79, 80, 81, 82, 83, 100, 140, 200];
pub const SWEEP_H: [u16; 14] = [7, 8, 9, 11, 12, 14, 15, 21, 22, 23, 24, 30, 40, 60];

/// A sampled set of (width, height) sizes: every breakpoint width and every
/// breakpoint height appears (a full cross product was ~60 s of debug-build
/// rendering across four sweeps).
pub fn sweep_sizes() -> Vec<(u16, u16)> {
    let mut v = Vec::new();
    for (i, &w) in SWEEP_W.iter().enumerate() {
        v.push((w, SWEEP_H[(i * 3) % SWEEP_H.len()]));
        v.push((w, SWEEP_H[(i * 3 + 7) % SWEEP_H.len()]));
    }
    for (j, &h) in SWEEP_H.iter().enumerate() {
        v.push((SWEEP_W[(j * 5 + 2) % SWEEP_W.len()], h));
    }
    v.sort_unstable();
    v.dedup();
    v
}

/// Render `p` at `w`x`h` through a real `Terminal` + `TestBackend`.
pub fn render<P: Picker>(p: &mut P, w: u16, h: u16) -> Buffer {
    let mut t = Terminal::new(TestBackend::new(w, h)).unwrap();
    t.draw(|f| {
        let a = f.area();
        p.render(a, f.buffer_mut())
    })
    .unwrap();
    t.backend().buffer().clone()
}

/// Draw with a closure into a fresh `w`x`h` buffer (for chrome helpers).
pub fn draw(w: u16, h: u16, f: impl FnOnce(Rect, &mut Buffer)) -> Buffer {
    let area = Rect::new(0, 0, w, h);
    let mut b = Buffer::empty(area);
    f(area, &mut b);
    b
}

/// Rows as the terminal shows them: a wide symbol hides the cells it covers.
pub fn lines(buf: &Buffer) -> Vec<String> {
    let a = buf.area;
    (a.top()..a.bottom())
        .map(|y| {
            let mut s = String::new();
            let mut skip = 0;
            for x in a.left()..a.right() {
                if skip > 0 {
                    skip -= 1;
                    continue;
                }
                let sym = buf[(x, y)].symbol();
                skip = sym.width().saturating_sub(1);
                s.push_str(sym);
            }
            s
        })
        .collect()
}

/// The screen as text, trailing spaces trimmed (snapshot format).
pub fn text(buf: &Buffer) -> String {
    lines(buf)
        .iter()
        .map(|l| l.trim_end())
        .collect::<Vec<_>>()
        .join("\n")
}

/// Render a picker and return its text.
pub fn render_text<P: Picker>(p: &mut P, w: u16, h: u16) -> String {
    text(&render(p, w, h))
}

fn snapshot_path(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/ui_snapshots/v2")
        .join(format!("{name}.txt"))
}

/// Compare `got` with `tests/ui_snapshots/v2/<name>.txt`; with
/// `UPDATE_SNAPSHOTS=1` write it instead.
pub fn assert_snapshot(name: &str, got: &str) {
    let path = snapshot_path(name);
    let got = format!("{}\n", got.trim_end_matches('\n'));
    if std::env::var_os("UPDATE_SNAPSHOTS").is_some_and(|v| v == "1") {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, &got).unwrap();
        return;
    }
    let want = std::fs::read_to_string(&path).unwrap_or_else(|_| {
        panic!("missing snapshot {name}: run with UPDATE_SNAPSHOTS=1 to create it")
    });
    if got != want {
        let diff: Vec<String> = got
            .lines()
            .zip(want.lines())
            .enumerate()
            .filter(|(_, (a, b))| a != b)
            .map(|(i, (a, b))| format!("row {i}\n  got:  {a}\n  want: {b}"))
            .take(6)
            .collect();
        panic!(
            "snapshot {name} differs ({} vs {} rows):\n{}\n(UPDATE_SNAPSHOTS=1 to accept)",
            got.lines().count(),
            want.lines().count(),
            diff.join("\n")
        );
    }
}

/// SPEC §8: every row has the frame's display width, the four rounded
/// corners are there, every row starts and ends with a border glyph, and no
/// wide symbol covers a cell that holds something else.
pub fn assert_frame_geometry(buf: &Buffer) {
    let a = buf.area;
    let (w, h) = (a.width as usize, a.height as usize);
    let rows = lines(buf);
    let dump = || rows.join("\n");
    for (y, row) in rows.iter().enumerate() {
        assert_eq!(row.width(), w, "row {y} width at {w}x{h}:\n{}", dump());
        let first = row.chars().next().unwrap();
        let last = row.chars().last().unwrap();
        let (l, r) = match y {
            0 => ("╭", "╮"),
            _ if y == h - 1 => ("╰", "╯"),
            _ => ("│├", "│┤"),
        };
        assert!(
            l.contains(first),
            "row {y} starts with {first:?} at {w}x{h}:\n{}",
            dump()
        );
        assert!(
            r.contains(last),
            "row {y} ends with {last:?} at {w}x{h}:\n{}",
            dump()
        );
    }
    for y in a.top()..a.bottom() {
        for x in a.left()..a.right() {
            let cw = buf[(x, y)].symbol().width() as u16;
            for dx in 1..cw {
                if let Some(c) = buf.cell((x + dx, y)) {
                    assert!(
                        c.symbol().trim().is_empty(),
                        "wide symbol at ({x},{y}) covers {:?} at {w}x{h}:\n{}",
                        c.symbol(),
                        dump()
                    );
                }
            }
        }
    }
}

/// Frame geometry at 30x8 and above; below that the "terminal too small"
/// screen replaces the frame.
pub fn assert_geometry_or_too_small(buf: &Buffer) {
    let a = buf.area;
    if a.width < 30 || a.height < 8 {
        let t = text(buf);
        assert!(
            t.contains("terminal too small"),
            "{}x{}:\n{t}",
            a.width,
            a.height
        );
    } else {
        assert_frame_geometry(buf);
    }
}

/// The style of the cell at (x, y).
pub fn style_at(buf: &Buffer, x: u16, y: u16) -> Style {
    buf[(x, y)].style()
}

/// No cell carries a foreground or background colour.
pub fn assert_no_color(buf: &Buffer) {
    for (i, c) in buf.content.iter().enumerate() {
        let none = |col: Color| col == Color::Reset;
        assert!(
            none(c.fg) && none(c.bg),
            "cell {i} ({:?}) has colour fg={:?} bg={:?}",
            c.symbol(),
            c.fg,
            c.bg
        );
    }
}

/// (x, y) of the first cell whose row text contains `needle`, at the column
/// where it starts (counted in cells, so wide symbols count double).
pub fn find(buf: &Buffer, needle: &str) -> Option<(u16, u16)> {
    let rows = lines(buf);
    rows.iter().enumerate().find_map(|(y, row)| {
        let i = row.find(needle)?;
        Some((buf.area.x + row[..i].width() as u16, buf.area.y + y as u16))
    })
}
