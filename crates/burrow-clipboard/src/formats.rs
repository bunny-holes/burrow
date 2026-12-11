#[cfg(any(target_os = "macos", test))]
pub(crate) fn concealed(names: impl IntoIterator<Item = impl AsRef<str>>) -> bool {
    names.into_iter().any(|name| {
        matches!(
            name.as_ref(),
            "org.nspasteboard.ConcealedType" | "org.nspasteboard.TransientType"
        )
    })
}

#[cfg(any(windows, test))]
pub(crate) const EXCLUDE: &str = "ExcludeClipboardContentFromMonitorProcessing";
#[cfg(any(windows, test))]
pub(crate) const HISTORY: &str = "CanIncludeInClipboardHistory";

#[cfg(any(windows, test))]
pub(crate) fn windows_concealed<'a>(
    names: impl IntoIterator<Item = &'a str>,
    history: Option<u32>,
) -> bool {
    names
        .into_iter()
        .any(|name| name == EXCLUDE || (name == HISTORY && matches!(history, None | Some(0))))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn privacy_markers_take_precedence_over_text() {
        for marker in [
            "org.nspasteboard.ConcealedType",
            "org.nspasteboard.TransientType",
        ] {
            assert!(concealed(["public.utf8-plain-text", marker]));
        }
        assert!(!concealed(["public.utf8-plain-text"]));
    }

    #[test]
    fn windows_exclusions_and_unreadable_history_flags_hide_text() {
        let exclude = "ExcludeClipboardContentFromMonitorProcessing";
        let history = "CanIncludeInClipboardHistory";
        assert!(windows_concealed([exclude, history], Some(1)));
        assert!(windows_concealed([history], Some(0)));
        assert!(windows_concealed([history], None));
        assert!(!windows_concealed([history], Some(1)));
        assert!(!windows_concealed([], None));
    }
}
