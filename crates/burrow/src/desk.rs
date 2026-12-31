//! The desk window with the core behind it on a thread of this process, as on macOS and Linux.

use std::thread;

use async_channel::Receiver;
use burrow_app::{Ending, Msg, Outbox, mailbox, run};
use saseon::{App, AsyncApp};
use tokio::runtime::Handle;

use crate::core::Core;
use crate::remote_screens;

/// Opens the desk window and starts the core on its own thread. When the core ends, this ends GPUI. The screens of other
/// computers connect on `runtime`.
pub(crate) fn open(cx: &mut App, core: Core, runtime: Handle) {
    #[cfg(target_os = "macos")]
    if let Some(bundle) = crate::app_bundle::path() {
        cx.set_restart_path(bundle);
    }
    cx.set_app_identity(crate::APP_ID, crate::APP_NAME);
    let (to_core, inbox) = mailbox();
    let remote_screens = remote_screens::starter(runtime, to_core.clone());
    let ui = burrow_ui::open_desk(cx, to_core.clone(), remote_screens);
    #[cfg(target_os = "macos")]
    if let Err(error) = burrow_ui::show_tray(cx, to_core.clone()) {
        tracing::warn!(%error, "no icon in the menu bar, so Close ends Burrow");
    }
    let (state, ports) = core.ports(Box::new(ui.presenter), Box::new(ui.notifier));

    // The sender is never used to send: dropping it, when the core returns or a panic unwinds out of it, is the
    // signal that the core is over.
    let (core_over, core_ended) = async_channel::bounded::<()>(1);
    let spawned = thread::Builder::new().name("core".into()).spawn(move || {
        let _core_over = core_over;
        run(state, ports, &inbox)
    });
    let core = match spawned {
        Ok(core) => core,
        Err(error) => {
            tracing::error!(%error, "the core thread did not start");
            cx.quit();
            return;
        }
    };

    end_gpui_when_the_core_ends(cx, core, core_ended.clone());
    end_the_core_when_gpui_quits(cx, to_core, core_ended);
}

/// Quit and both kinds of restart wait for the core to release input and stop every port.
fn end_gpui_when_the_core_ends(
    cx: &mut App,
    core: thread::JoinHandle<Ending>,
    core_ended: Receiver<()>,
) {
    cx.spawn(async move |cx: &mut AsyncApp| {
        let _ = core_ended.recv().await;
        let ending = core.join().unwrap_or_else(|_| {
            tracing::error!("the core thread panicked");
            Ending::Quit
        });
        cx.update(|cx| match ending {
            Ending::Quit => cx.quit(),
            // Opens the app anew once this process is gone, so the two never run at once.
            Ending::StartAgain => cx.restart(),
            Ending::Updated(sharing) => {
                let arguments = match sharing {
                    burrow_app::Sharing::On => vec![],
                    burrow_app::Sharing::Stopped => vec!["--sharing-stopped".into()],
                };
                cx.set_restart_arguments(arguments);
                cx.restart();
            }
        });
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
