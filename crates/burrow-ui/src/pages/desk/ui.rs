//! The desk's views and its screen.

mod access_view;
mod airdrop_notice_view;
mod board_card_view;
mod board_view;
mod desk_screen;
mod elsewhere_view;
mod inspector_view;
mod notices;
mod outside_view;
mod pairing_hint_view;
mod pairing_screen;
mod pairing_view;
mod permissions_view;
mod remote_desktop_view;
mod shelf_card_view;
mod shelf_view;
mod toasts;
mod told;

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
#[cfg(debug_assertions)]
pub(crate) use notices::notice;
pub(crate) use notices::{NoticeState, Notices, ShowDesk, ShowShelf};
#[cfg(debug_assertions)]
pub(crate) use outside_view::OutsideView;
pub(crate) use outside_view::{OutsideCard, OutsideState};
pub(crate) use pairing_hint_view::PairingHintState;
#[cfg(debug_assertions)]
pub(crate) use pairing_hint_view::PairingHintView;
pub(crate) use pairing_screen::{Namesake, PairingAskState, PairingScreen};
#[cfg(debug_assertions)]
pub(crate) use pairing_view::{PairingState, PairingView, code_field, pairing_dialog_of};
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
pub(crate) use toasts::toast;
pub(crate) use toasts::{ToastNews, ToastState};
