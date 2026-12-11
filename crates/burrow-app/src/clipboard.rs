//! Sharing a clipboard with the connected computers the user placed on the desk.

use burrow_domain::{Copied, Notice, NoticeKind};

use crate::logged::Short;
use crate::port::transport::ConnectionId;
use crate::update::announce;
use crate::{Changed, Effect, State};

pub(crate) fn copied(state: &State, copied: &Copied, effects: &mut Vec<Effect>) {
    let before = effects.len();
    for (connection, fingerprint) in state.connections.peers() {
        if state.computer_on_desk(fingerprint).is_some() {
            effects.push(Effect::SendClipboard {
                connection,
                copied: copied.clone(),
            });
        }
    }
    let computers = effects.len() - before;
    tracing::info!(
        bytes = copied.bytes(),
        too_big = matches!(copied, Copied::TooBig { .. }),
        computers,
        "copied on this computer: sending to {computers} computers on the desk"
    );
}

pub(crate) fn received(
    state: &mut State,
    connection: ConnectionId,
    copied: Copied,
    effects: &mut Vec<Effect>,
) -> Changed {
    let sender = state
        .connections
        .fingerprint_on(connection)
        .and_then(|fingerprint| Some((Short(fingerprint), state.computer_on_desk(fingerprint)?)));
    let Some((fingerprint, computer)) = sender else {
        tracing::info!(
            ?connection,
            "a clipboard from an untrusted connection was dropped"
        );
        return Changed::No;
    };
    match copied {
        Copied::Text(text) => {
            tracing::info!(name = %computer.name, %fingerprint, bytes = text.len(), "a clipboard came");
            effects.push(Effect::WriteClipboard(text));
            Changed::No
        }
        Copied::TooBig { bytes } => {
            tracing::info!(name = %computer.name, %fingerprint, bytes, "a clipboard too big to share came");
            // The user copied something on another computer. Only automatic connection news waits during startup.
            let notice = Notice {
                kind: NoticeKind::ClipboardTooBig,
                computer: computer.clone(),
            };
            announce(state, notice, effects)
        }
    }
}
