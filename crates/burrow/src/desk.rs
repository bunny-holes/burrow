//! The desk window with the real core behind it.

use std::time::Duration;
use std::{panic, thread};

use async_channel::Receiver;
use burrow_app::{Msg, Outbox, Ports, State, mailbox, run};
use burrow_discovery::MdnsDiscovery;
use burrow_domain::{Computer, Fingerprint};
use burrow_input::{LetGo, SystemInputCapture, SystemInputEmulation};
use burrow_net::QuicTransport;
use burrow_store::FileStore;
use gpui::{App, AsyncApp};

use crate::clock::SystemClock;

/// What the OS calls this app: the Windows AUMID, the Linux application id. macOS reads the bundle's own, which
/// `scripts/bundle-macos.sh` sets the same way. A debug build is another app, so its notification settings and
/// permissions never mix with a release's or with Burrow 1.x's, which used the release id.
const APP_ID: &str = if cfg!(debug_assertions) {
    "io.github.bunny-holes.burrow.dev"
} else {
    "io.github.bunny-holes.burrow"
};
pub(crate) const APP_NAME: &str = if cfg!(debug_assertions) {
    "Burrow Dev"
} else {
    "Burrow"
};

/// How long a panic waits for what was put in to be let go before the process ends.
const LET_GO_ON_PANIC: Duration = Duration::from_millis(300);

/// Opens the desk window and starts the core on its own thread. When the core ends, this ends GPUI.
pub(crate) fn open(
    cx: &mut App,
    this_computer: Computer,
    this_fingerprint: Fingerprint,
    transport: QuicTransport,
    store: FileStore,
) {
    cx.set_app_identity(APP_ID, APP_NAME);
    let (to_core, inbox) = mailbox();
    let ui = burrow_ui::open_desk(cx, to_core.clone());
    let input_emulation = SystemInputEmulation::new();
    let_go_on_panic(input_emulation.letting_go());
    let ports = Ports {
        discovery: Box::new(MdnsDiscovery::new()),
        transport: Box::new(transport),
        presenter: Box::new(ui.presenter),
        notifier: Box::new(ui.notifier),
        store: Box::new(store),
        clipboard: Box::new(burrow_clipboard::SystemClipboard::default()),
        input_capture: Box::new(SystemInputCapture::new()),
        input_emulation: Box::new(input_emulation),
        clock: Box::new(SystemClock::start()),
    };

    // The sender is never used to send: dropping it, when the core returns or a panic unwinds out of it, is the
    // signal that the core is over.
    let (core_over, core_ended) = async_channel::bounded::<()>(1);
    let spawned = thread::Builder::new().name("core".into()).spawn(move || {
        let _core_over = core_over;
        run(State::new(this_computer, this_fingerprint), ports, &inbox);
    });
    let core = match spawned {
        Ok(core) => core,
        Err(error) => {
            tracing::error!(%error, "the core thread did not start");
            cx.quit();
            return;
        }
    };

    quit_gpui_when_the_core_ends(cx, core, core_ended.clone());
    end_the_core_when_gpui_quits(cx, to_core, core_ended);
}

/// A panic ends the process, and macOS keeps a key or button down that a process put in and never let go of: so what
/// was put in is let go first, then the hook that logs the panic runs.
fn let_go_on_panic(let_go: LetGo) {
    let previous = panic::take_hook();
    panic::set_hook(Box::new(move |info| {
        let _ = let_go.now(LET_GO_ON_PANIC);
        previous(info);
    }));
}

/// The only place GPUI is ended by the app itself: Close and Cmd-Q reach it as `Msg::Quit`, which stops the core.
fn quit_gpui_when_the_core_ends(
    cx: &mut App,
    core: thread::JoinHandle<()>,
    core_ended: Receiver<()>,
) {
    cx.spawn(async move |cx: &mut AsyncApp| {
        let _ = core_ended.recv().await;
        if core.join().is_err() {
            tracing::error!("the core thread panicked");
        }
        cx.update(|cx| cx.quit());
    })
    .detach();
}

/// GPUI can end first (the Dock's Quit, logging out): the core is asked to quit and given the time GPUI allows.
fn end_the_core_when_gpui_quits(cx: &mut App, to_core: Outbox, core_ended: Receiver<()>) {
    cx.on_app_quit(move |_| {
        to_core.send(Msg::Quit);
        let core_ended = core_ended.clone();
        async move {
            let _ = core_ended.recv().await;
        }
    })
    .detach();
}
