fn open_desk(cx: &mut App) {
    saseon::open_window(WindowOptions::default(), cx, build).detach();
}

fn open_framed_by_hand(cx: &mut App) {
    let options = WindowOptions {
        window_decorations: Some(WindowDecorations::Client),
        ..WindowOptions::default()
    };
    cx.open_window(options, build).detach();
}
