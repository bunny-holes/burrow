//! What the desk tells beside the board: a title over a few words, and what can be done about it under them.

use saseon::a11y::static_text;
use saseon::label::Label;
use saseon::space::Space;
use saseon::text::Step;
use saseon::theme::{Theme, Tone};
use saseon::{
    Div, InteractiveElement as _, ParentElement as _, SharedString, Styled as _, StyledExt as _,
    ThemeStyled as _, div,
};

/// `title` over `words`, each read where it stands by the ids given. A test finds the whole by `selector`.
pub(super) fn told(
    selector: &'static str,
    (title_id, title): (&'static str, impl Into<SharedString>),
    (words_id, words): (&'static str, impl Into<SharedString>),
    theme: &Theme,
) -> Div {
    let (title, words) = (title.into(), words.into());
    div()
        .debug_selector(move || selector.to_owned())
        .v_flex()
        .flex_none()
        .gap_by(Space::Near)
        .tone(Tone::Ink, theme)
        .child(static_text(title_id, title.clone(), Label::title(title)))
        .child(static_text(
            words_id,
            words.clone(),
            div().step(Step::Body).child(words),
        ))
}
