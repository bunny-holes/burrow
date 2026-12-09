//! The window and the tray in GPUI, and the Presenter and Notifier adapters.

#![forbid(unsafe_code)]

mod app;
mod pages;
mod shared;

pub use app::notifier::UiPresenter;
pub use app::window::open_desk;
/// The asset source of the app: the bin gives it to `Application::with_assets`.
pub use shared::assets::Assets;
