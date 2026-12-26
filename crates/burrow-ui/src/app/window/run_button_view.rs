//! The run button of the toolbar: it acts only once held down, for what is hard to take back. How a hold is drawn, what
//! ends it and what it says when it ended early are saseon's.

use std::time::Duration;

use saseon::button::{Button, ButtonVariants};
use saseon::{App, IconName, IntoElement, RenderOnce, Window, prelude::FluentBuilder as _};

use super::toolbar_view::Running;
use crate::shared::callback::Callback;

/// How long the button must be held: the draft's `HOLD_MS` (`hold.ts`).
pub(crate) const HOLD: Duration = Duration::from_millis(800);

/// One button for both, so the focus stays on it when it flips: the power sign on the accent while sharing, a bare ring
/// while stopped. Holding it flips it.
#[derive(IntoElement)]
pub(crate) struct RunButtonView {
    running: Running,
    on_held: Callback<()>,
}

impl RunButtonView {
    pub(crate) fn new(running: Running, on_held: Callback<()>) -> Self {
        Self { running, on_held }
    }
}

impl RenderOnce for RunButtonView {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let on_held = self.on_held;
        let is_on = matches!(self.running, Running::On { .. });
        let (icon, name, hint, early) = if is_on {
            (
                IconName::Power,
                "Stop",
                "Hold to stop",
                "Keep holding to stop",
            )
        } else {
            (
                IconName::Off,
                "Start",
                "Hold to start",
                "Keep holding to start",
            )
        };
        Button::icon_only("toolbar-run", icon, name)
            .tooltip(hint)
            .hold_hint(early)
            .on_hold(HOLD, move |held, window, cx| on_held(held, window, cx))
            .when(is_on, ButtonVariants::primary)
    }
}
