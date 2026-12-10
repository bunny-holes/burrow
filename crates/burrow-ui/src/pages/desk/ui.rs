//! The desk's views and its screen.

mod desk_screen;
mod notice_card_view;
mod notice_screen;
mod shelf_card_view;
mod shelf_view;

pub(crate) use desk_screen::DeskScreen;
#[cfg(test)]
pub(crate) use notice_card_view::NOTICE_FADE;
pub(crate) use notice_card_view::NoticeCardState;
#[cfg(debug_assertions)]
pub(crate) use notice_card_view::{NoticeCardActions, NoticeCardView, NoticeMotion};
pub(crate) use notice_screen::{NoticeScreen, ShowShelf};
pub(crate) use shelf_card_view::ShelfCardState;
pub(crate) use shelf_view::ShelfState;
#[cfg(debug_assertions)]
pub(crate) use shelf_view::ShelfView;
