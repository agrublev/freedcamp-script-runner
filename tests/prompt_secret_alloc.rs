//! A secret typed past its reserved capacity must not leave an unwiped copy
//! behind: a counting allocator checks every freed buffer for the typed
//! pattern (its own test binary, so the global allocator sees only this).
use fsr::ui::prompt::{App, TextScreen};
use fsr::ui::{Input, Picker};
use ratatui::layout::Rect;
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::SeqCst};

/// A run of this many typed bytes in a freed buffer counts as a leak.
const RUN: usize = 64;
/// The byte typed (as 'Z'); nothing else in this test makes long runs of it.
const B: u8 = b'Z';

static WATCH: AtomicBool = AtomicBool::new(false);
static LEAKS: AtomicUsize = AtomicUsize::new(0);

struct Spy;

unsafe impl GlobalAlloc for Spy {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        // SAFETY: forwarded unchanged to the system allocator.
        unsafe { System.alloc(l) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        if WATCH.load(SeqCst) && l.size() >= RUN {
            // SAFETY: `p` is a live allocation of `l.size()` bytes until the
            // dealloc below.
            let bytes = unsafe { std::slice::from_raw_parts(p, l.size()) };
            if bytes.windows(RUN).any(|w| w.iter().all(|&b| b == B)) {
                LEAKS.fetch_add(1, SeqCst);
            }
        }
        // SAFETY: forwarded unchanged to the system allocator.
        unsafe { System.dealloc(p, l) }
    }
    // no realloc override: the default allocs, copies and deallocs, so a
    // grown String's old buffer passes through `dealloc` above
}

#[global_allocator]
static A: Spy = Spy;

#[test]
fn typing_past_the_secret_capacity_wipes_the_old_buffer() {
    let area = Rect::new(0, 0, 100, 30);
    let mut s = TextScreen::secret(App::new("Encryption"), "Secret key", "");
    WATCH.store(true, SeqCst);
    for _ in 0..1100 {
        s.handle(Input::Char('Z'), area);
    }
    WATCH.store(false, SeqCst);
    assert_eq!(s.value().len(), 1100);
    assert_eq!(
        LEAKS.load(SeqCst),
        0,
        "a freed buffer still held the secret"
    );
}
