use burrow_app::port::Sink;
use burrow_app::port::clipboard::{Clipboard, Error, Event};
use burrow_domain::ClipboardText;

use crate::SystemClipboard;

impl Clipboard for SystemClipboard {
    fn start(&mut self, _sink: Sink<Event>) -> Result<(), Error> {
        Err(Error::Failed("not on this OS yet".into()))
    }

    fn write(&mut self, _text: &ClipboardText) {}
    fn stop(&mut self) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn watching_is_unavailable() {
        assert_eq!(
            SystemClipboard::default().start(Sink::new(|_| {})),
            Err(Error::Failed("not on this OS yet".into()))
        );
    }
}
