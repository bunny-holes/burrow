fn passes(press: Callback<ClickEvent>) -> impl IntoElement {
    div()
        .id("shelf")
        .role(Role::Region)
        .child(Button::new("place").label("Place").on_click(press))
}

fn fails(press: Callback<ClickEvent>) -> impl IntoElement {
    div().id("place").role(Role::Button).on_click(press)
}
