//! The desk window with the real core behind it.

use std::time::Duration;
use std::{panic, thread};

use async_channel::Receiver;
use burrow_app::{Msg, Outbox, Ports, State, mailbox, run};
use burrow_commands::{LocalCommands, SshRemote};
use burrow_discovery::MdnsDiscovery;
use burrow_domain::{Computer, Fingerprint};
use burrow_input::{LetGo, SystemInputCapture, SystemInputEmulation};
use burrow_net::QuicTransport;
use burrow_store::FileStore;
use gpui::{App, AsyncApp};

use crate::clock::SystemClock;

/// The Windows AUMID and Linux application id. On macOS, `scripts/bundle-macos.sh` sets the same bundle id.
/// Debug and release builds are the same app and share permissions and notification settings.
const APP_ID: &str = "io.github.bunny-holes.burrow";
pub(crate) const APP_NAME: &str = "Burrow";

/// How long a panic waits for what was put in to be let go before the process ends.
const LET_GO_ON_PANIC: Duration = Duration::from_millis(300);

/// The adapters made before the window, from this computer's identity and data folder.
pub(crate) struct Adapters {
    pub(crate) transport: QuicTransport,
    pub(crate) store: FileStore,
    pub(crate) commands: LocalCommands,
}

/// Opens the desk window and starts the core on its own thread. When the core ends, this ends GPUI.
pub(crate) fn open(
    cx: &mut App,
    this_computer: Computer,
    this_fingerprint: Fingerprint,
    adapters: Adapters,
) {
    let Adapters {
        transport,
        store,
        commands,
    } = adapters;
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
        commands: Box::new(commands),
        remote: Box::new(SshRemote::system()),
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

/// Ask for release before logging the panic. If the emulator thread itself panics, it cannot service the
/// request, and a release build aborts without running its unwinding cleanup.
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
