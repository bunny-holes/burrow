//! The desk screen: the shelf of computers heard nearby.

mod api;
mod ui;

#[cfg(test)]
pub(crate) use ui::NOTICE_FADE;
pub(crate) use ui::{DeskScreen, NoticeScreen, ShowShelf};
// For the Library, which draws the shelf in every state it can be in.
#[cfg(debug_assertions)]
pub(crate) use ui::{
    NoticeCardActions, NoticeCardState, NoticeCardView, NoticeMotion, ShelfCardState, ShelfState,
    ShelfView,
};
