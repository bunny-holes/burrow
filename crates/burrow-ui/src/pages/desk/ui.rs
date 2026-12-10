//! The desk's views and its screen.

mod board_card_view;
mod board_view;
mod card_face;
mod desk_screen;
mod inspector_view;
mod notice_card_view;
mod notice_screen;
mod shelf_card_view;
mod shelf_view;

pub(crate) use board_card_view::{BoardCardState, CardLook};
#[cfg(debug_assertions)]
pub(crate) use board_view::{BoardPicking, BoardView};
pub(crate) use board_view::{BoardState, JoinLook, JoinState};
pub(crate) use desk_screen::DeskScreen;
pub(crate) use inspector_view::InspectorState;
#[cfg(debug_assertions)]
pub(crate) use inspector_view::InspectorView;
#[cfg(test)]
pub(crate) use notice_card_view::NOTICE_FADE;
pub(crate) use notice_card_view::NoticeCardState;
#[cfg(debug_assertions)]
pub(crate) use notice_card_view::{NoticeCardActions, NoticeCardView, NoticeMotion};
pub(crate) use notice_screen::{NoticeScreen, ShowDesk, ShowShelf};
pub(crate) use shelf_card_view::{ShelfCardLook, ShelfCardState};
pub(crate) use shelf_view::ShelfState;
#[cfg(debug_assertions)]
pub(crate) use shelf_view::{ShelfActions, ShelfView};
