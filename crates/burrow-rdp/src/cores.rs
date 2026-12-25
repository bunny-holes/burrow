//! What the other computer draws, taken apart by several cores at once.

use std::num::NonZeroUsize;
use std::thread;

use ironrdp_graphics::progressive::{TileExecutor, TileJob};

/// The most cores a screen takes. Past this one is not done sooner, and the rest of the computer is wanted too.
const MOST: usize = 8;

/// Fewer tiles than this for a core are done before another has started on them.
const LEAST_EACH: usize = 8;

/// Decodes the tiles of a change on several cores. A whole screen is a thousand of them, and one core takes longer over
/// it than a screen shows it for.
pub(crate) struct Cores(usize);

impl Cores {
    pub(crate) fn new() -> Self {
        Self(
            thread::available_parallelism()
                .map_or(1, NonZeroUsize::get)
                .min(MOST),
        )
    }

    /// How many tiles each core gets of `count`.
    fn each(&self, count: usize) -> usize {
        count.div_ceil(self.0).max(LEAST_EACH)
    }
}

impl TileExecutor for Cores {
    fn run(&self, jobs: &mut [TileJob<'_>]) {
        let mut parts = jobs.chunks_mut(self.each(jobs.len()));
        let own = parts.next();
        thread::scope(|scope| {
            for part in parts {
                scope.spawn(|| part.iter_mut().for_each(TileJob::run));
            }
            // This thread is one of them.
            own.into_iter().flatten().for_each(TileJob::run);
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_small_change_stays_on_one_core_and_a_large_one_is_shared() {
        let cores = Cores(8);
        assert_eq!(1_usize.div_ceil(cores.each(1)), 1);
        assert_eq!(8_usize.div_ceil(cores.each(8)), 1);
        assert_eq!(20_usize.div_ceil(cores.each(20)), 3);
        assert_eq!(1000_usize.div_ceil(cores.each(1000)), 8);
    }
}
