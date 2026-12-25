//! The desk screen: the board of computers, the shelf of computers heard nearby, and the chosen computer.

mod api;
mod lib;
mod ui;

#[cfg(test)]
pub(crate) use ui::NOTICE_FADE;
pub(crate) use ui::{
    DeskScreen, MakeThisAPlace, NoticeScreen, OpenRemoteDesktop, PAIRING_DIALOG_KEYS,
    PairingScreen, ShowDesk, ShowShelf,
};
// For the Library, which draws the shelf in every state it can be in.
#[cfg(debug_assertions)]
pub(crate) use ui::{
    AccessState, AccessView, AirDropNoticeView, BoardCardState, BoardPicking, BoardState,
    BoardView, CardLook, ElsewhereActions, ElsewhereState, ElsewhereView, FarGroup, FarState,
    InspectorState, InspectorView, JoinLook, JoinState, LockScreen, NoticeCardActions,
    NoticeCardState, NoticeCardView, NoticeMotion, OutsideState, OutsideView, PairingDialogActions,
    PairingDialogState, PairingDialogView, PairingHintState, PairingHintView, PermissionsState,
    PermissionsView, RemoteDesktopOffer, RemoteDesktopOffersView, RemoteDesktopState,
    RemoteDesktopSwitch, RemoteDesktopView, ShelfActions, ShelfCardLook, ShelfCardState,
    ShelfState, ShelfView, SshOffer, TailscaleState, ToastNews, code_field, toast,
};
