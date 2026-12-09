//! The desk's views and its screen.

mod desk_screen;
mod shelf_card_view;
mod shelf_view;

pub(crate) use desk_screen::DeskScreen;
pub(crate) use shelf_card_view::ShelfCardState;
pub(crate) use shelf_view::ShelfState;
#[cfg(debug_assertions)]
pub(crate) use shelf_view::ShelfView;
