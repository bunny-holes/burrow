fn logo(window: &mut Window, colour: Hsla) {
    window.paint_path(PathBuilder::fill(), colour);
}
