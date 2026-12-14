//! jeopseon's `put` only enqueues. Observe activity at the OS instead of acknowledging
//! an input just because the core dispatched it. Never retain keys, text or coordinates.

#[cfg(target_os = "macos")]
mod macos {
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, mpsc};
    use std::thread::{self, JoinHandle};
    use std::time::Duration;

    use burrow_app::port::input_emulation::Error;
    use core_foundation::{base::TCFType, runloop::CFRunLoop, string::CFString};
    use core_graphics::event::{
        CGEventTap, CGEventTapLocation, CGEventTapOptions, CGEventTapPlacement, CGEventType,
        CallbackResult, EventField,
    };

    pub(crate) struct Progress {
        seen: Arc<AtomicBool>,
        stop: Arc<AtomicBool>,
        run_loop: CFRunLoop,
        thread: Option<JoinHandle<()>>,
    }

    impl Progress {
        pub(crate) fn start() -> Result<Self, Error> {
            let seen = Arc::new(AtomicBool::new(false));
            let stop = Arc::new(AtomicBool::new(false));
            let (started, ready) = mpsc::channel();
            let thread = thread::Builder::new()
                .name("burrow-input-progress".into())
                .spawn({
                    let seen = seen.clone();
                    let stop = stop.clone();
                    move || observe(seen, &stop, &started)
                })
                .map_err(|error| Error::Failed(error.to_string()))?;
            let run_loop = ready
                .recv()
                .map_err(|_| Error::Failed("cannot observe input in this session".into()))?;
            Ok(Self {
                seen,
                stop,
                run_loop,
                thread: Some(thread),
            })
        }

        pub(crate) fn take(&mut self) -> bool {
            self.seen.swap(false, Ordering::Relaxed)
        }
    }

    /// Downstream of the HID tap: a local hand or another program is not evidence of our input.
    fn observe(seen: Arc<AtomicBool>, stop: &AtomicBool, started: &mpsc::Sender<CFRunLoop>) {
        use CGEventType::{
            FlagsChanged, KeyDown, KeyUp, LeftMouseDown, LeftMouseDragged, LeftMouseUp, MouseMoved,
            OtherMouseDown, OtherMouseDragged, OtherMouseUp, RightMouseDown, RightMouseDragged,
            RightMouseUp, ScrollWheel, TapDisabledByTimeout, TapDisabledByUserInput,
        };

        let own = i64::from(std::process::id());
        let Ok(tap) = CGEventTap::new(
            CGEventTapLocation::Session,
            CGEventTapPlacement::TailAppendEventTap,
            CGEventTapOptions::ListenOnly,
            vec![
                MouseMoved,
                LeftMouseDragged,
                RightMouseDragged,
                OtherMouseDragged,
                LeftMouseDown,
                LeftMouseUp,
                RightMouseDown,
                RightMouseUp,
                OtherMouseDown,
                OtherMouseUp,
                KeyDown,
                KeyUp,
                FlagsChanged,
                ScrollWheel,
            ],
            move |_, kind, event| {
                if matches!(kind, TapDisabledByTimeout | TapDisabledByUserInput) {
                    CFRunLoop::get_current().stop();
                } else if event.get_integer_value_field(EventField::EVENT_SOURCE_UNIX_PROCESS_ID)
                    == own
                {
                    seen.store(true, Ordering::Relaxed);
                }
                CallbackResult::Keep
            },
        ) else {
            return;
        };
        let Ok(source) = tap.mach_port().create_runloop_source(0) else {
            return;
        };
        let run_loop = CFRunLoop::get_current();
        let mode = CFString::from_static_string("kCFRunLoopDefaultMode");
        run_loop.add_source(&source, mode.as_concrete_TypeRef());
        tap.enable();
        if started.send(run_loop.clone()).is_err() {
            return;
        }
        while !stop.load(Ordering::Relaxed) {
            // Bound shutdown even if stop() raced the start of this slice.
            let result = CFRunLoop::run_in_mode(
                mode.as_concrete_TypeRef(),
                Duration::from_millis(100),
                false,
            );
            if matches!(
                result,
                core_foundation::runloop::CFRunLoopRunResult::Stopped
            ) {
                tap.enable();
            }
        }
        run_loop.remove_source(&source, mode.as_concrete_TypeRef());
    }

    impl Drop for Progress {
        fn drop(&mut self) {
            self.stop.store(true, Ordering::Relaxed);
            self.run_loop.stop();
            if let Some(thread) = self.thread.take() {
                let _ = thread.join();
            }
        }
    }
}

#[cfg(target_os = "macos")]
pub(crate) use macos::Progress;

#[cfg(not(target_os = "macos"))]
pub(crate) struct Progress(Option<u32>);

#[cfg(not(target_os = "macos"))]
impl Progress {
    pub(crate) fn start() -> Result<Self, burrow_app::port::input_emulation::Error> {
        last_input().map(|time| Self(Some(time))).ok_or_else(|| {
            burrow_app::port::input_emulation::Error::Failed(
                "cannot read this session's input time".into(),
            )
        })
    }

    pub(crate) fn take(&mut self) -> bool {
        let now = last_input();
        now.is_some() && std::mem::replace(&mut self.0, now) != now
    }
}

#[cfg(windows)]
#[expect(
    unsafe_code,
    reason = "GetLastInputInfo writes the session's last input tick"
)]
fn last_input() -> Option<u32> {
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};

    let mut info = LASTINPUTINFO {
        cbSize: size_of::<LASTINPUTINFO>() as u32,
        dwTime: 0,
    };
    // SAFETY: info is writable and has the size the API expects for the duration of the call.
    unsafe { GetLastInputInfo(&raw mut info) }
        .as_bool()
        .then_some(info.dwTime)
}

#[cfg(not(any(target_os = "macos", windows)))]
fn last_input() -> Option<u32> {
    None
}
