//! Start-up milestones for performance work: `WIIM_RS_TIMING=1` prints each one once to
//! stderr with the milliseconds since the process started. Off, it costs one atomic load.

use std::sync::{Mutex, OnceLock};
use std::time::Instant;

struct Timing {
    start: Instant,
    seen: Mutex<Vec<&'static str>>,
}

static TIMING: OnceLock<Option<Timing>> = OnceLock::new();

/// Call first thing in `main`: the clock starts here.
pub fn start() {
    TIMING.get_or_init(|| {
        std::env::var_os("WIIM_RS_TIMING").map(|_| Timing {
            start: Instant::now(),
            seen: Mutex::default(),
        })
    });
    mark("main");
}

/// Print `what` with the elapsed time, the first time it happens.
pub fn mark(what: &'static str) {
    let Some(Some(t)) = TIMING.get() else {
        return;
    };
    let mut seen = t.seen.lock().unwrap();
    if !seen.contains(&what) {
        seen.push(what);
        eprintln!(
            "{:>7.1} ms  {what}",
            t.start.elapsed().as_secs_f64() * 1000.0
        );
    }
}
