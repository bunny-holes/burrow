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
        read_change(&mut last, || generation.get(), || panic!("unchanged")),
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
        read_change(
            &mut last,
            || generation.get(),
            || panic!("already delivered")
        ),
        None
    );
}
