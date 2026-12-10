pub(crate) fn concealed(names: impl IntoIterator<Item = impl AsRef<str>>) -> bool {
    names.into_iter().any(|name| {
        matches!(
            name.as_ref(),
            "org.nspasteboard.ConcealedType" | "org.nspasteboard.TransientType"
        )
    })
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
}
