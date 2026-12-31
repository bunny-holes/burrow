//! A non-activating window over the user's work, even when the desk is put away.

use saseon::space::Space;
use saseon::{
    App, AppContext as _, Bounds, Context, Entity, IntoElement, Render, Window, WindowBounds,
    WindowKind, WindowOptions, px,
};

use super::return_keys_view::{RETURN_SIZE, ReturnKeysView};
use crate::shared::text::GIVE_BACK;

pub(crate) struct ReturnKeysWindow;

impl Render for ReturnKeysWindow {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        ReturnKeysView(GIVE_BACK)
    }
}

fn options(cx: &App) -> WindowOptions {
    let size = RETURN_SIZE;
    let display = cx.active_display().or_else(|| cx.primary_display());
    let display_id = display.as_ref().map(|display| display.id());
    let mut bounds = Bounds::centered(display_id, size, cx);
    if let Some(display) = display {
        let area = display.visible_bounds();
        bounds.origin.y = area.bottom() - size.height - px(Space::Margin.px());
    }
    WindowOptions {
        display_id,
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        titlebar: None,
        kind: WindowKind::PopUp,
        focus: false,
        is_resizable: false,
        is_minimizable: false,
        ..WindowOptions::default()
    }
}

/// The desk holds this only while sending. A quick return can outpace the OS opening the window.
pub(crate) struct ReturnKeys;

impl ReturnKeys {
    pub(crate) fn show(cx: &mut App) -> Entity<Self> {
        cx.new(|cx| {
            let opening =
                saseon::open_window(options(cx), cx, |_, cx| cx.new(|_| ReturnKeysWindow));
            cx.spawn(async move |owner, cx| {
                let Ok((handle, _)) = opening.await else {
                    return;
                };
                cx.update(|cx| {
                    let close = move |cx: &mut App| {
                        handle
                            .update(cx, |_, window, _| window.remove_window())
                            .ok();
                    };
                    if let Some(owner) = owner.upgrade() {
                        owner.update(cx, |_, cx| cx.on_release(move |_, cx| close(cx)).detach());
                    } else {
                        close(cx);
                    }
                });
            })
            .detach();
            Self
        })
    }
}

#[cfg(test)]
mod tests {
    use saseon::TestAppContext;
    use saseon::theme::{Theme, ThemeMode};

    use crate::app::theme;

    use super::*;

    #[saseon::test]
    fn the_hint_does_not_ask_for_focus_or_a_title_bar(cx: &mut TestAppContext) {
        let options = cx.read(options);
        assert_eq!(options.kind, WindowKind::PopUp);
        assert!(!options.focus);
        assert!(options.titlebar.is_none());
    }

    #[saseon::test]
    fn a_return_before_the_window_opens_leaves_no_hint(cx: &mut TestAppContext) {
        cx.update(|cx| {
            saseon::init(cx);
            cx.set_global(Theme::new(theme::SCHEME, ThemeMode::Light));
            drop(ReturnKeys::show(cx));
        });
        cx.run_until_parked();
        assert_eq!(cx.windows(), vec![]);
    }
}
