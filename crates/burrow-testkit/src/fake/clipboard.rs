use super::lock;
use burrow_app::port::Sink;
use burrow_app::port::clipboard::{Clipboard, Error, Event};
use burrow_domain::{ClipboardText, Copied};
use std::sync::{Arc, Mutex};

#[derive(Default)]
struct Record {
    sink: Option<Sink<Event>>,
    written: Vec<ClipboardText>,
}

/// A clipboard shared with the test, which can make a copy as another program would.
#[derive(Clone, Default)]
pub struct FakeClipboard {
    record: Arc<Mutex<Record>>,
}

impl FakeClipboard {
    pub fn copy(&self, text: &str) {
        if let Some(sink) = &lock(&self.record).sink {
            sink.send(Event::Copied(Copied::from_text(text)));
        }
    }

    pub fn written(&self) -> Vec<ClipboardText> {
        lock(&self.record).written.clone()
    }
}

impl Clipboard for FakeClipboard {
    fn start(&mut self, sink: Sink<Event>) -> Result<(), Error> {
        lock(&self.record).sink = Some(sink);
        Ok(())
    }

    fn write(&mut self, text: &ClipboardText) {
        let mut record = lock(&self.record);
        if record.sink.is_some() {
            record.written.push(text.clone());
        }
    }

    fn stop(&mut self) {
        lock(&self.record).sink = None;
    }
}
