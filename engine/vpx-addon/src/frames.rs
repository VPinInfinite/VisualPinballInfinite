//! How fast VPX drew a game, timed between its frames (`OnPrepareFrame`), where the app asks for it
//! (`VPI_FRAMES`, a file it names): the frames, the seconds they took and the usual time between
//! two, the median, written as the game ends — for the app to say after a game in a VR headset when
//! it was drawn too slowly to play there, which VPX's log doesn't tell.

use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Instant;

/// The longest time between two frames counted apart, in milliseconds: anything slower counts as
/// this.
const SLOWEST_MS: usize = 500;

struct Frames {
    to: PathBuf,
    first: Option<Instant>,
    last: Option<Instant>,
    count: u64,
    /// How many times two frames were each number of milliseconds apart, rounded.
    apart: Vec<u32>,
}

static FRAMES: Mutex<Option<Frames>> = Mutex::new(None);

/// A game started: timed where the app asks for it.
pub fn start() {
    let to = std::env::var_os("VPI_FRAMES").filter(|f| !f.is_empty()).map(PathBuf::from);
    if let Ok(mut f) = FRAMES.lock() {
        *f = to.map(|to| Frames { to, first: None, last: None, count: 0, apart: vec![0; SLOWEST_MS + 1] });
    }
}

/// A frame VPX is about to draw.
pub fn frame() {
    let Ok(mut f) = FRAMES.try_lock() else { return };
    let Some(f) = f.as_mut() else { return };
    let now = Instant::now();
    if let Some(last) = f.last {
        let ms = (now - last).as_secs_f64() * 1000.0;
        f.apart[(ms.round() as usize).min(SLOWEST_MS)] += 1;
    } else {
        f.first = Some(now);
    }
    f.last = Some(now);
    f.count += 1;
}

/// The game ended: what was timed written where the app asked, as JSON.
pub fn end() {
    let Some(f) = FRAMES.lock().ok().and_then(|mut f| f.take()) else { return };
    let seconds = f.first.zip(f.last).map_or(0.0, |(a, b)| (b - a).as_secs_f64());
    let text = format!("{{\"frames\":{},\"seconds\":{seconds:.1},\"medianMs\":{}}}", f.count, median(&f.apart));
    let _ = std::fs::write(&f.to, text);
}

/// The median of times counted by millisecond: the time at which half of them have been counted.
fn median(apart: &[u32]) -> usize {
    let all: u64 = apart.iter().map(|&n| u64::from(n)).sum();
    let mut seen = 0u64;
    for (ms, &n) in apart.iter().enumerate() {
        seen += u64::from(n);
        if all > 0 && seen * 2 >= all {
            return ms;
        }
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_usual_time_between_frames() {
        let mut apart = vec![0u32; SLOWEST_MS + 1];
        // mostly 14 ms apart (72 a second), a few stalls
        apart[14] = 90;
        apart[120] = 10;
        assert_eq!(median(&apart), 14);
        // mostly 400 ms and slower: two or three frames a second
        apart[SLOWEST_MS] = 200;
        assert_eq!(median(&apart), SLOWEST_MS);
        assert_eq!(median(&vec![0; SLOWEST_MS + 1]), 0);
    }
}
