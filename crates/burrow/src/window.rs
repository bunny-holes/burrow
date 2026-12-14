//! The desk window alone, its core in another process: on Windows the core runs in the service, as SYSTEM in the
//! session on the computer's screen, and this window in the session of the person signed in there.

use std::thread;

use burrow_app::{Msg, mailbox};
use burrow_pipe::Greeted;
use gpui::{App, AsyncApp};
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::runtime::Handle;

/// Opens the desk window on a pipe its core welcomed. The window ends when it is closed, or when the core hangs up:
/// the service stopped, or the screen moved to another session.
#[cfg_attr(
    not(windows),
    expect(
        dead_code,
        reason = "only Windows splits the core from its window; built everywhere so every OS checks it"
    )
)]
pub(crate) fn open<S>(cx: &mut App, runtime: &Handle, core: Greeted<S>)
where
    S: AsyncRead + AsyncWrite + Unpin + Send + 'static,
{
    cx.set_app_identity(crate::APP_ID, crate::APP_NAME);
    let (to_core, inbox) = mailbox();
    let ui = burrow_ui::open_desk(cx, to_core.clone());
    let hung_up = to_core.clone();
    let window_end = core.carry(
        runtime,
        Box::new(ui.presenter),
        Box::new(ui.notifier),
        move || hung_up.send(Msg::Quit),
    );

    // The sender is never used to send: dropping it, once the relay returned at `Quit`, ends GPUI.
    let (relay_over, relay_ended) = async_channel::bounded::<()>(1);
    let spawned = thread::Builder::new().name("relay".into()).spawn(move || {
        let _relay_over = relay_over;
        window_end.relay(&inbox);
    });
    if let Err(error) = spawned {
        tracing::error!(%error, "the relay thread did not start");
        cx.quit();
        return;
    }
    cx.spawn(async move |cx: &mut AsyncApp| {
        let _ = relay_ended.recv().await;
        cx.update(|cx| cx.quit());
    })
    .detach();
    // GPUI can end first (logging out): the relay ends with it. The core goes on for the screen.
    cx.on_app_quit(move |_| {
        to_core.send(Msg::Quit);
        async {}
    })
    .detach();
}
