//! Sharing a clipboard with the computers the user placed on the desk that placed this one too.

use burrow_domain::{Computer, Contents, Copied, Notice, NoticeKind};

use crate::logged::Short;
use crate::pairing;
use crate::port::transport::ConnectionId;
use crate::update::announce;
use crate::{Changed, ClipboardSize, Effect, LastClipboard, State};

fn last_clipboard(from: &Computer, copied: &Copied) -> LastClipboard {
    let bytes = copied.bytes();
    let size = match copied {
        Copied::Whole(Contents::Text(_)) => ClipboardSize::Text { bytes },
        Copied::Whole(Contents::Image(_)) => ClipboardSize::Image { bytes },
        Copied::TooBig { .. } => ClipboardSize::TooBig { bytes },
    };
    LastClipboard {
        from: from.clone(),
        size,
    }
}

/// What the log calls it. What was copied is never logged.
fn kind(copied: &Copied) -> &'static str {
    match copied {
        Copied::Whole(Contents::Text(_)) => "text",
        Copied::Whole(Contents::Image(_)) => "image",
        Copied::TooBig { .. } => "too big",
    }
}

/// After every message: the transport takes the clipboards of a computer paired with this one and of no other, so it is
/// told of each connection on which that changed. What anybody else sends then never fills this computer's memory
/// (#143). A computer that comes off the desk is no longer paired.
pub(crate) fn tell_whose_to_take(state: &mut State, effects: &mut Vec<Effect>) {
    for standing in state.connections.iter_mut() {
        if standing.takes_clipboards == standing.paired {
            continue;
        }
        standing.takes_clipboards = standing.paired;
        effects.push(if standing.paired {
            Effect::TakeClipboards(standing.id)
        } else {
            Effect::RefuseClipboards(standing.id)
        });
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
        kind = kind(copied),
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
    tracing::info!(
        name = %computer.name,
        %fingerprint,
        bytes = copied.bytes(),
        kind = kind(&copied),
        "a clipboard came"
    );
    match copied {
        Copied::Whole(contents) => {
            effects.push(Effect::WriteClipboard(contents));
        }
        Copied::TooBig { .. } => {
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
