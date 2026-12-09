//! The desk screen: the shelf of computers heard nearby.

mod api;
mod ui;

pub(crate) use ui::DeskScreen;
// For the Library, which draws the shelf in every state it can be in.
#[cfg(debug_assertions)]
pub(crate) use ui::{
    NoticeCardActions, NoticeCardState, NoticeCardView, ShelfCardState, ShelfState, ShelfView,
};
