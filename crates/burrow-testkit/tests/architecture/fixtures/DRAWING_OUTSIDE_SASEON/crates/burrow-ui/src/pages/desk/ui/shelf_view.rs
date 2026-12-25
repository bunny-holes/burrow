fn passes() -> impl IntoElement {
    div().child(live_ring(16.)).child(Icon::new(IconName::Link))
}

fn fails() -> impl IntoElement {
    div().child(svg().path("icons/link.svg"))
}
