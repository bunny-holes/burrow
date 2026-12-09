//! The desk screen: the shelf of computers heard nearby.

mod api;
mod ui;

pub(crate) use ui::DeskScreen;
#[cfg(test)]
pub(crate) use ui::NOTICE_FADE;
// For the Library, which draws the shelf in every state it can be in.
#[cfg(debug_assertions)]
pub(crate) use ui::{
    NoticeCardActions, NoticeCardState, NoticeCardView, NoticeMotion, ShelfCardState, ShelfState,
    ShelfView,
};
