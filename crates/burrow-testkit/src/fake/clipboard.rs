use super::Observed;
use burrow_app::port::Sink;
use burrow_app::port::clipboard::{Clipboard, Error, Event};
use burrow_domain::{ClipboardText, Copied};
use std::sync::Arc;

#[derive(Default)]
struct Record {
    sink: Option<Sink<Event>>,
    written: Vec<ClipboardText>,
}

/// A clipboard shared with the test, which can make a copy as another program would.
#[derive(Clone)]
pub struct FakeClipboard {
    record: Arc<Observed<Record>>,
}

impl Default for FakeClipboard {
    fn default() -> Self {
        Self {
            record: Observed::new(),
        }
    }
}

impl FakeClipboard {
    pub fn wait_for_write(&self) {
        self.record
            .wait_until("a clipboard write", |record| !record.written.is_empty());
    }

    pub fn copy(&self, text: &str) {
        if let Some(sink) = &self.record.lock().sink {
            sink.send(Event::Copied(Copied::from_text(text)));
        }
    }

    pub fn written(&self) -> Vec<ClipboardText> {
        self.record.lock().written.clone()
    }
}

impl Clipboard for FakeClipboard {
    fn start(&mut self, sink: Sink<Event>) -> Result<(), Error> {
        self.record.lock().sink = Some(sink);
        Ok(())
    }

    fn write(&mut self, text: &ClipboardText) {
        self.record.change(|record| {
            if record.sink.is_some() {
                record.written.push(text.clone());
            }
        });
    }

    fn stop(&mut self) {
        self.record.lock().sink = None;
    }
}
