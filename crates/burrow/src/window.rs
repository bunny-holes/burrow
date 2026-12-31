//! The desk window alone, its core in another process: on Windows the core runs in the service, as SYSTEM in the
//! session on the computer's screen, and this window in the session of whoever opened it, at the screen or over Remote
//! Desktop.

use std::thread;

use burrow_app::mailbox;
use burrow_pipe::{Error, Reach, Reached};
use saseon::{App, AsyncApp, SharedString};
use tokio::runtime::Handle;

use crate::remote_screens;

/// Opens the desk window on a core that welcomed it. The screens of other computers connect on `runtime`, from this
/// process: the core, which runs as the system, has no part in them. The window stays when the core ends and another starts, as when
/// the screen moves to another session; when none comes, a window says why in its place.
#[cfg_attr(
    not(windows),
    expect(
        dead_code,
        reason = "only Windows splits the core from its window; built everywhere so every OS checks it"
    )
)]
pub(crate) fn open<R: Reach>(cx: &mut App, core: Reached<R>, runtime: Handle) {
    cx.set_app_identity(crate::APP_ID, crate::APP_NAME);
    // Only a window that already had a matching core can be restarted after an update.
    #[cfg(windows)]
    let installed = std::env::var_os("ProgramFiles")
        .map(|root| {
            std::path::PathBuf::from(root)
                .join("Burrow")
                .join("burrow.exe")
        })
        .filter(|path| std::env::current_exe().as_ref().ok() == Some(path));
    let (to_core, inbox) = mailbox();
    let remote_screens = remote_screens::starter(runtime, to_core.clone());
    let ui = burrow_ui::open_desk(cx, to_core.clone(), remote_screens);

    let (over, relay_over) = async_channel::bounded(1);
    let window = to_core.clone();
    let spawned = thread::Builder::new().name("relay".into()).spawn(move || {
        let ended = core.carry(
            Box::new(ui.presenter),
            Box::new(ui.notifier),
            &inbox,
            window,
        );
        // Refused only once GPUI ended, and then nobody waits to hear it.
        let _ = over.try_send(ended);
    });
    if let Err(error) = spawned {
        tracing::error!(%error, "the relay thread did not start");
        cx.quit();
        return;
    }
    cx.spawn(async move |cx: &mut AsyncApp| {
        let ended = relay_over.recv().await;
        cx.update(|cx| match ended {
            #[cfg(windows)]
            Ok(Err(Error::OtherBuild)) if installed.is_some() => {
                cx.set_restart_path(installed.expect("the window runs from the installation"));
                cx.restart();
            }
            Ok(Err(error)) => {
                tracing::error!(%error, "the window has no core any more");
                burrow_ui::open_no_desk(cx, why(&error));
            }
            Ok(Ok(())) | Err(_) => cx.quit(),
        });
    })
    .detach();
    // GPUI can end first (logging out): the relay ends with it. The core goes on for the screen.
    cx.on_app_quit(move |_| {
        to_core.send(burrow_app::Msg::Quit);
        async {}
    })
    .detach();
}

#[cfg_attr(
    not(windows),
    expect(
        dead_code,
        reason = "only Windows splits the core from its window; built everywhere so every OS checks it"
    )
)]
pub(crate) fn open_without_core(cx: &mut App, error: &Error) {
    open_saying(cx, why(error));
}

/// Says why there is no desk, in the desk's place: `burrow` was started from its icon as often as not, where nobody
/// reads a log.
pub(crate) fn open_saying(cx: &mut App, why: impl Into<SharedString>) {
    cx.set_app_identity(crate::APP_ID, crate::APP_NAME);
    burrow_ui::open_no_desk(cx, why);
}

/// Why there is no desk, and what the user can do about it.
pub(crate) fn why(error: &Error) -> String {
    let remedy = match error {
        Error::NoCore => {
            "To install and start it, run burrow service install in a terminal opened as administrator."
        }
        Error::Busy => "Close that window first. Another person signed in here may have it open.",
        Error::OtherBuild => {
            "Close Burrow and open the one in Program Files, or run burrow service install with this one."
        }
        Error::NotSignedIn | Error::NotTheSystem | Error::Failed(_) => {
            return format!("{}.", capitalized(&error.to_string()));
        }
    };
    format!("{}. {remedy}", capitalized(&error.to_string()))
}

fn capitalized(sentence: &str) -> String {
    let mut letters = sentence.chars();
    letters.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(letters).collect()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_missing_service_says_how_to_install_it() {
        assert_eq!(
            why(&Error::NoCore),
            "Burrow's service is not running on this computer. To install and start it, run burrow service install in a \
             terminal opened as administrator."
        );
    }

    #[test]
    fn every_reason_reads_as_sentences() {
        for error in [
            Error::NoCore,
            Error::Busy,
            Error::NotSignedIn,
            Error::NotTheSystem,
            Error::OtherBuild,
            Error::Failed("it broke".into()),
        ] {
            let why = why(&error);

            assert!(why.starts_with(char::is_uppercase), "{why}");
            assert!(why.ends_with('.'), "{why}");
        }
    }
}
