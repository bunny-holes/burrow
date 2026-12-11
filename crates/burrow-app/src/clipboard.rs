//! Sharing a clipboard with the computers the user placed on the desk that placed this one too.

use burrow_domain::{Computer, Copied, Notice, NoticeKind};

use crate::logged::Short;
use crate::pairing;
use crate::port::transport::ConnectionId;
use crate::update::announce;
use crate::{Changed, ClipboardSize, Effect, LastClipboard, State};

fn last_clipboard(from: &Computer, copied: &Copied) -> LastClipboard {
    let bytes = copied.bytes();
    let size = match copied {
        Copied::Text(_) => ClipboardSize::Text { bytes },
        Copied::TooBig { .. } => ClipboardSize::TooBig { bytes },
    };
    LastClipboard {
        from: from.clone(),
        size,
    }
}

pub(crate) fn copied(state: &mut State, copied: &Copied, effects: &mut Vec<Effect>) -> Changed {
    let before = effects.len();
    for (connection, fingerprint) in state.connections.peers() {
        if pairing::is_paired(state, fingerprint) {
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
    if computers == 0 {
        return Changed::No;
    }
    let last = last_clipboard(&state.this_computer, copied);
    if state.last_clipboard.as_ref() == Some(&last) {
        return Changed::No;
    }
    state.last_clipboard = Some(last);
    Changed::Yes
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
        .filter(|&fingerprint| pairing::is_paired(state, fingerprint))
        .and_then(|fingerprint| Some((Short(fingerprint), state.computer_on_desk(fingerprint)?)));
    let Some((fingerprint, computer)) = sender else {
        tracing::info!(
            ?connection,
            "a clipboard from an untrusted connection was dropped"
        );
        return Changed::No;
    };
    let last = last_clipboard(computer, &copied);
    match copied {
        Copied::Text(text) => {
            tracing::info!(name = %computer.name, %fingerprint, bytes = text.len(), "a clipboard came");
            effects.push(Effect::WriteClipboard(text));
        }
        Copied::TooBig { bytes } => {
            tracing::info!(name = %computer.name, %fingerprint, bytes, "a clipboard too big to share came");
            // The user copied something on another computer. Only automatic connection news waits during startup.
            let notice = Notice {
                kind: NoticeKind::ClipboardTooBig,
                computer: computer.clone(),
            };
            announce(state, notice, effects);
        }
    }
    state.last_clipboard = Some(last);
    Changed::Yes
}
