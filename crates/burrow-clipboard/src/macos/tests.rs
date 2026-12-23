use super::*;
use std::cell::Cell;

#[test]
fn denied_background_access_requires_permission() {
    assert!(matches!(
        check_access(NSPasteboardAccessBehavior::AlwaysDeny),
        Err(Error::PermissionNeeded(_))
    ));
    for allowed in [
        NSPasteboardAccessBehavior::Default,
        NSPasteboardAccessBehavior::Ask,
        NSPasteboardAccessBehavior::AlwaysAllow,
    ] {
        assert_eq!(check_access(allowed), Ok(()));
    }
}

#[test]
fn unchanged_generations_do_not_read_and_a_change_during_a_read_is_discarded() {
    let generation = Cell::new(1);
    let mut last = 1;
    assert_eq!(
        read_change::<Copied>(&mut last, || generation.get(), || panic!("unchanged")),
        None
    );
    generation.set(2);
    assert_eq!(
        read_change(
            &mut last,
            || generation.get(),
            || {
                generation.set(3);
                Some(Copied::from_text("stale"))
            }
        ),
        None
    );
    assert_eq!(
        read_change(
            &mut last,
            || generation.get(),
            || Some(Copied::from_text("new"))
        ),
        Some(Copied::from_text("new"))
    );
    assert_eq!(
        read_change::<Copied>(
            &mut last,
            || generation.get(),
            || panic!("already delivered")
        ),
        None
    );
}

/// A pasteboard no other program looks at, so the user's own is left alone.
struct OwnBoard(Retained<NSPasteboard>);

impl OwnBoard {
    fn new() -> Self {
        Self(NSPasteboard::pasteboardWithUniqueName())
    }

    fn put(&self, name: &NSString, bytes: &[u8]) {
        assert!(
            self.0
                .setData_forType(Some(&NSData::with_bytes(bytes)), name)
        );
    }

    fn copied(&self) -> Option<Copied> {
        read(&self.0)?.into_copied()
    }
}

impl Drop for OwnBoard {
    fn drop(&mut self) {
        // SAFETY: it takes nothing and returns nothing, and this pasteboard is no one else's.
        let () = unsafe { msg_send![&*self.0, releaseGlobally] };
    }
}

/// A TIFF of two by one pixels, red and blue, made by hand: its directory, then the pixels.
fn tiff() -> Vec<u8> {
    let entry = |tag: u16, kind: u16, count: u32, value: u32| {
        [
            &tag.to_le_bytes()[..],
            &kind.to_le_bytes(),
            &count.to_le_bytes(),
            &value.to_le_bytes(),
        ]
        .concat()
    };
    let entries = [
        entry(256, 4, 1, 2),
        entry(257, 4, 1, 1),
        entry(258, 3, 3, 128),
        entry(259, 3, 1, 1),
        entry(262, 3, 1, 2),
        entry(273, 4, 1, 134),
        entry(277, 3, 1, 3),
        entry(278, 4, 1, 1),
        entry(279, 4, 1, 6),
    ];
    let mut tiff = b"II*\0\x08\0\0\0\x09\0".to_vec();
    tiff.extend(entries.concat());
    tiff.extend([0; 4]);
    tiff.resize(128, 0);
    tiff.extend([8, 0, 8, 0, 8, 0]);
    tiff.extend([255, 0, 0, 0, 0, 255]);
    tiff
}

#[test]
fn a_png_is_shared_as_it_is_and_a_tiff_as_a_png() {
    let board = OwnBoard::new();
    let png = burrow_testkit::build::png(4, 3);
    board.0.clearContents();
    board.put(tiff_type(), &tiff());
    let Some(Copied::Whole(Contents::Image(made))) = board.copied() else {
        panic!("a TIFF is shared");
    };
    assert_eq!(made.as_png()[16..24], [0, 0, 0, 2, 0, 0, 0, 1]);

    board.put(png_type(), &png);
    assert_eq!(board.copied(), Copied::from_png(png));
}

#[test]
fn text_goes_before_a_picture_and_the_icon_of_a_file_stays() {
    let board = OwnBoard::new();
    let png = burrow_testkit::build::png(4, 3);
    board.0.clearContents();
    board.put(png_type(), &png);
    board.put(text_type(), b"cells");
    assert_eq!(board.copied(), Some(Copied::from_text("cells")));

    board.0.clearContents();
    board.put(png_type(), &png);
    board.put(file_type(), b"file:///tmp/a.png");
    assert_eq!(board.copied(), None);
}

#[test]
fn a_concealed_picture_stays_here() {
    let board = OwnBoard::new();
    board.0.clearContents();
    board.put(png_type(), &burrow_testkit::build::png(4, 3));
    board.put(&NSString::from_str("org.nspasteboard.ConcealedType"), b"");
    assert_eq!(board.copied(), None);
}

#[test]
fn a_picture_with_too_many_pixels_only_tells_its_size() {
    let board = OwnBoard::new();
    board.0.clearContents();
    board.put(png_type(), &burrow_testkit::build::png(8001, 5000));
    assert_eq!(board.copied(), Some(Copied::TooBig { bytes: 120_015_000 }));
}

#[test]
fn what_is_written_reads_back_the_same() {
    let board = OwnBoard::new();
    let picture = Copied::from_png(burrow_testkit::build::png(4, 3)).expect("a PNG");
    for copied in [Copied::from_text("한"), picture] {
        let Copied::Whole(contents) = &copied else {
            panic!("both are small");
        };
        let generation = write(&board.0, contents);
        assert_eq!(generation, board.0.changeCount());
        assert_eq!(board.copied(), Some(copied));
    }
}
