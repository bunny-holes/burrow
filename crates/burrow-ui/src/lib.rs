//! The window and the tray in GPUI, and the Presenter and Notifier adapters.

// Only `app::motion` calls the OS, to read the reduced-motion setting; it opens this with `#[expect(unsafe_code)]`.
#![deny(unsafe_code)]

mod app;
mod entities;
mod pages;
mod shared;

/// Opens the Library, the app's stories in one window: the bin calls it for `--library`, in debug builds only.
#[cfg(debug_assertions)]
pub use app::library::open_library;
pub use app::notifier::{UiAdapters, UiNotifier, UiPresenter, bring_desk_forward};
#[cfg(target_os = "macos")]
pub use app::tray::{TrayError, show_tray};
pub use app::window::{StartRemoteScreen, UiScreenPresenter, open_desk, open_no_desk};
/// The asset source of the app: the bin gives it to `Application::with_assets`.
pub use saseon::assets::Assets;
