fn passes(theme: &Theme) -> impl IntoElement {
    div()
        .w(px(260.))
        .pad(Space::Gap)
        .fill(Fill::Panel, theme)
        .child(div().step(Step::Body).tone(Tone::Muted, theme))
        .h(px(Step::Body.line_height()))
}

fn fails(theme: &Theme) -> impl IntoElement {
    div().w(px(260.)).child(div().text_size(px(13.)))
}
