//! The ports on an OS lan-mouse's crates are not used on yet: they start with an error and do nothing else.

use burrow_app::port::Sink;
use burrow_app::port::input_capture::{self, InputCapture};
use burrow_app::port::input_emulation::{self, InputEmulation};
use burrow_domain::{Edge, Input};

const NOT_HERE: &str = "not on this OS yet";

pub struct LanMouseCapture;

impl LanMouseCapture {
    pub fn new() -> Self {
        Self
    }
}

impl Default for LanMouseCapture {
    fn default() -> Self {
        Self::new()
    }
}

impl InputCapture for LanMouseCapture {
    fn start(&mut self, _sink: Sink<input_capture::Event>) -> Result<(), input_capture::Error> {
        Err(input_capture::Error::Failed(NOT_HERE.to_owned()))
    }

    fn watch(&mut self, _edges: &[Edge]) {}

    fn release(&mut self) {}

    fn watch_own_input(&mut self, _watch: bool) {}

    fn stop(&mut self) {}
}

pub struct LanMouseEmulation;

impl LanMouseEmulation {
    pub fn new() -> Self {
        Self
    }

    pub fn letting_go(&self) -> LetGo {
        LetGo
    }
}

/// Nothing is put in on this OS, so there is nothing to let go of.
#[derive(Clone)]
pub struct LetGo;

impl LetGo {
    pub fn now(&self, _patience: std::time::Duration) {}
}

impl Default for LanMouseEmulation {
    fn default() -> Self {
        Self::new()
    }
}

impl InputEmulation for LanMouseEmulation {
    fn start(&mut self) -> Result<(), input_emulation::Error> {
        Err(input_emulation::Error::Failed(NOT_HERE.to_owned()))
    }

    fn emulate(&mut self, _input: Input) {}

    fn release_all(&mut self) {}

    fn stop(&mut self) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn starting_is_refused_and_the_rest_does_nothing() {
        let mut capture = LanMouseCapture::new();
        let mut emulation = LanMouseEmulation::new();

        assert!(matches!(
            capture.start(Sink::new(|_| {})),
            Err(input_capture::Error::Failed(_))
        ));
        assert!(matches!(
            emulation.start(),
            Err(input_emulation::Error::Failed(_))
        ));
        capture.watch(&[Edge::Left]);
        capture.release();
        capture.watch_own_input(true);
        capture.stop();
        emulation.release_all();
        emulation.stop();
    }
}
