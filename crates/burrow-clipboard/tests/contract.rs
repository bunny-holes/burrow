//! Manual checks. Run serially with `cargo nextest run -p burrow-clipboard --run-ignored only -j1`.
#![cfg(any(target_os = "macos", windows))]

use burrow_clipboard::SystemClipboard;
use burrow_testkit::contract::clipboard;

#[cfg(target_os = "macos")]
fn copy(text: &str) {
    use objc2_app_kit::{NSPasteboard, NSPasteboardTypeString};
    use objc2_foundation::NSString;
    let board = NSPasteboard::generalPasteboard();
    board.clearContents();
    // SAFETY: AppKit defines the immutable string type for the lifetime of this process.
    assert!(board.setString_forType(&NSString::from_str(text), unsafe { NSPasteboardTypeString }));
}

#[cfg(windows)]
fn copy(text: &str) {
    clipboard_win::set_clipboard_string(text).expect("the manual test can write the clipboard");
}

#[cfg(target_os = "macos")]
fn current_text() -> Option<String> {
    use objc2_app_kit::{NSPasteboard, NSPasteboardTypeString};
    // SAFETY: AppKit defines the immutable string type for the lifetime of this process.
    NSPasteboard::generalPasteboard()
        .stringForType(unsafe { NSPasteboardTypeString })
        .map(|value| value.to_string())
}

#[cfg(windows)]
fn current_text() -> Option<String> {
    clipboard_win::get_clipboard_string().ok()
}

#[test]
#[ignore = "changes the real clipboard; run by hand"]
fn what_is_written_is_not_told_back() {
    copy("before the Burrow write");
    let text = clipboard::text_from_another_computer();
    clipboard::what_is_written_is_not_told_back(&mut SystemClipboard::default(), &text, || {
        assert!(
            current_text().as_deref() == Some("from another computer"),
            "the queued write must reach the clipboard"
        );
    });
}

#[test]
#[ignore = "changes the real clipboard; run by hand"]
fn a_copy_made_elsewhere_is_told() {
    clipboard::a_copy_made_elsewhere_is_told(&mut SystemClipboard::default(), copy);
}

#[test]
#[ignore = "changes the real clipboard; run by hand"]
fn starting_again_stops_first() {
    clipboard::starting_again_stops_first(&mut SystemClipboard::default(), copy);
}

#[test]
#[ignore = "changes the real clipboard; run by hand"]
fn nothing_is_told_after_stop() {
    clipboard::nothing_is_told_after_stop(&mut SystemClipboard::default(), copy);
}

#[test]
#[ignore = "changes the real clipboard; run by hand"]
fn stopping_twice_does_nothing() {
    clipboard::stopping_twice_does_nothing(&mut SystemClipboard::default());
}

#[test]
#[ignore = "changes the real clipboard; run by hand"]
fn stopping_what_never_started_does_nothing() {
    clipboard::stopping_what_never_started_does_nothing(&mut SystemClipboard::default());
}

/// A real PNG of two by one pixels, red and blue.
#[cfg(windows)]
fn red_and_blue() -> Vec<u8> {
    let mut png = Vec::new();
    let mut encoder = png::Encoder::new(&mut png, 2, 1);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().expect("a header");
    writer
        .write_image_data(&[255, 0, 0, 0, 0, 255])
        .expect("pixels");
    writer.finish().expect("an end");
    png
}

/// The bitmap of the same picture, as another program puts it there: blue first, padded to four bytes.
#[cfg(windows)]
const RED_AND_BLUE: [u8; 8] = [0, 0, 255, 255, 0, 0, 0, 0];

#[cfg(windows)]
#[test]
#[ignore = "changes the real clipboard; run by hand"]
fn a_picture_from_another_computer_is_there_as_a_png_and_as_a_bitmap() {
    use burrow_domain::{ClipboardImage, Contents};
    use clipboard_win::{Clipboard, formats, raw, register_format};

    let sent = red_and_blue();
    let picture = Contents::Image(ClipboardImage::from_png(sent.clone()).expect("a PNG"));
    clipboard::what_is_written_is_not_told_back(&mut SystemClipboard::default(), &picture, || {
        let _open = Clipboard::new_attempts(10).expect("the clipboard opens");
        let read = |format| {
            let mut bytes = Vec::new();
            raw::get_vec(format, &mut bytes).expect("it is there");
            bytes
        };
        let png = register_format("PNG").expect("a format").get();
        // Windows may hand out more than was put there.
        assert!(read(png).starts_with(&sent));
        assert_eq!(read(formats::CF_DIB)[40..48], RED_AND_BLUE);
    });
}

#[cfg(windows)]
#[test]
#[ignore = "changes the real clipboard; run by hand"]
fn a_bitmap_copied_elsewhere_is_told_as_a_picture() {
    use std::sync::mpsc::channel;
    use std::time::Duration;

    use burrow_app::port::Sink;
    use burrow_app::port::clipboard::{Clipboard as _, Event};
    use burrow_domain::{Contents, Copied};
    use clipboard_win::{Clipboard, formats, raw};

    let mut board = SystemClipboard::default();
    let (heard, events) = channel();
    board
        .start(Sink::new(move |event| {
            let _ = heard.send(event);
        }))
        .expect("the clipboard is watched");
    let mut dib = Vec::new();
    for number in [40_u32, 2, 1, 24 << 16 | 1, 0, 0, 0, 0, 0, 0] {
        dib.extend(number.to_le_bytes());
    }
    dib.extend(RED_AND_BLUE);
    {
        let _open = Clipboard::new_attempts(10).expect("the clipboard opens");
        raw::set(formats::CF_DIB, &dib).expect("another program copies");
    }

    let Ok(Event::Copied(Copied::Whole(Contents::Image(image)))) =
        events.recv_timeout(Duration::from_secs(5))
    else {
        panic!("a picture is told");
    };
    let mut picture = png::Decoder::new(std::io::Cursor::new(image.as_png()))
        .read_info()
        .expect("a PNG");
    let mut pixels = vec![0; picture.output_buffer_size().expect("its size")];
    picture.next_frame(&mut pixels).expect("its pixels");
    assert_eq!(pixels, [255, 0, 0, 0, 0, 255]);
}
