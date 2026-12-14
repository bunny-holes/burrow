//! The adapters on this computer's own mouse and keyboard. They need a desktop, and on macOS the Accessibility and Input
//! Monitoring permissions for the program that runs them (the terminal), so they are ignored; `cargo nextest run -p
//! burrow-input --run-ignored only` runs them. They are short, and leave the pointer and keys as they were: no edge is
//! watched, the pointer moves by nothing, and no key or button goes down.

#![cfg(any(target_os = "macos", windows))]

use std::sync::mpsc;
use std::time::Duration;

use burrow_app::port::Sink;
use burrow_app::port::input_capture::{Event, InputCapture};
use burrow_app::port::input_emulation::InputEmulation;
use burrow_domain::{Input, KeyCode, Press};
use burrow_input::{SystemInputCapture, SystemInputEmulation};

#[test]
#[ignore = "needs a desktop, and on macOS Accessibility and Input Monitoring"]
fn the_capture_starts_again_and_tells_nothing_once_stopped() {
    let mut capture = SystemInputCapture::new();
    assert!(
        capture.permissions().controllable(),
        "grant input access before running this test"
    );
    let (told, heard) = mpsc::channel();
    let sink = Sink::new(move |event| {
        let _ = told.send(event);
    });

    capture.start(sink.clone()).expect("the capture starts");
    capture
        .start(sink)
        .expect("starting again stops the first, so one capture runs");
    capture.watch(&[]);
    capture.watch_own_input(true);
    capture.release();
    capture.stop();

    let after: Vec<Event> = heard.iter().collect();
    assert!(
        !after
            .iter()
            .any(|event| matches!(event, Event::Crossed { .. })),
        "nothing was crossed: {after:?}"
    );
}

#[test]
#[ignore = "needs a desktop, and on macOS Accessibility and Input Monitoring"]
fn the_emulator_puts_in_and_lets_go_in_time() {
    let mut emulation = SystemInputEmulation::new();
    let let_go = emulation.letting_go();
    // F19 reaches no program, and is never pressed here: a repeat and an up of a key not down are dropped.
    let f19 = KeyCode::from_usage(0x6E).expect("F19 is a key");

    assert!(
        let_go.now(Duration::ZERO),
        "nothing to let go before it starts"
    );
    emulation.start().expect("the emulator starts");
    emulation.emulate(Input::Motion { dx: 0.0, dy: 0.0 });
    #[cfg(target_os = "macos")]
    {
        let started = std::time::Instant::now();
        while !emulation.take_progress() {
            assert!(
                started.elapsed() < Duration::from_secs(1),
                "no input reached the session"
            );
            std::thread::yield_now();
        }
    }
    emulation.emulate(Input::KeyRepeat { key: f19 });
    emulation.emulate(Input::Key {
        key: f19,
        press: Press::Up,
    });
    emulation.release_all();

    assert!(
        let_go.now(Duration::from_secs(1)),
        "the emulator lets go from another thread in time"
    );
    emulation.stop();
    assert!(
        let_go.now(Duration::ZERO),
        "nothing to let go once it stops"
    );
}
