//! The desk's views and its screen.

mod access_view;
mod airdrop_notice_view;
mod board_card_view;
mod board_view;
mod card_face;
mod desk_screen;
mod elsewhere_view;
mod inspector_view;
mod notice_card_view;
mod notice_screen;
mod outside_view;
mod pairing_dialog_view;
mod pairing_hint_view;
mod pairing_screen;
mod permissions_view;
mod remote_desktop_view;
mod shelf_card_view;
mod shelf_view;
mod toast_screen;

pub(crate) use access_view::AccessState;
#[cfg(debug_assertions)]
pub(crate) use access_view::AccessView;
#[cfg(debug_assertions)]
pub(crate) use airdrop_notice_view::AirDropNoticeView;
pub(crate) use board_card_view::{BoardCardState, CardLook};
#[cfg(debug_assertions)]
pub(crate) use board_view::{BoardPicking, BoardView};
pub(crate) use board_view::{BoardState, JoinLook, JoinState};
pub(crate) use desk_screen::{
    DeskScreen, MakeThisAPlace, OpenRemoteDesktop, RemoteDesktopAsk, RemoveAsk, SshAsk, TrustAsk,
};
#[cfg(debug_assertions)]
pub(crate) use elsewhere_view::{ElsewhereActions, ElsewhereView};
pub(crate) use elsewhere_view::{ElsewhereState, FarGroup, FarState, TailscaleState};
#[cfg(debug_assertions)]
pub(crate) use inspector_view::InspectorView;
pub(crate) use inspector_view::{InspectorState, LockScreen, SshOffer};
#[cfg(test)]
pub(crate) use notice_card_view::NOTICE_FADE;
pub(crate) use notice_card_view::NoticeCardState;
#[cfg(debug_assertions)]
pub(crate) use notice_card_view::{NoticeCardActions, NoticeCardView, NoticeMotion};
pub(crate) use notice_screen::{NoticeScreen, ShowDesk, ShowShelf};
pub(crate) use outside_view::OutsideState;
#[cfg(debug_assertions)]
pub(crate) use outside_view::OutsideView;
pub(crate) use pairing_dialog_view::DIALOG_KEYS as PAIRING_DIALOG_KEYS;
#[cfg(debug_assertions)]
pub(crate) use pairing_dialog_view::{
    PairingDialogActions, PairingDialogState, PairingDialogView, code_field,
};
pub(crate) use pairing_hint_view::PairingHintState;
#[cfg(debug_assertions)]
pub(crate) use pairing_hint_view::PairingHintView;
pub(crate) use pairing_screen::{Namesake, PairingAskState, PairingScreen};
pub(crate) use permissions_view::PermissionsState;
#[cfg(debug_assertions)]
pub(crate) use permissions_view::PermissionsView;
pub(crate) use remote_desktop_view::{RemoteDesktopOffer, RemoteDesktopState, RemoteDesktopSwitch};
#[cfg(debug_assertions)]
pub(crate) use remote_desktop_view::{RemoteDesktopOffersView, RemoteDesktopView};
pub(crate) use shelf_card_view::{ShelfCardLook, ShelfCardState};
pub(crate) use shelf_view::ShelfState;
#[cfg(debug_assertions)]
pub(crate) use shelf_view::{ShelfActions, ShelfView};
#[cfg(debug_assertions)]
pub(crate) use toast_screen::toast;
pub(crate) use toast_screen::{ToastNews, ToastState};
