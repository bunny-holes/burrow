//! The folders a shell looks for programs in, as Windows keeps them: one text, with a semicolon between two folders.
//! What is there stays as it is, to the letter.

/// `path` with `folder` as its last; none when it is there already.
#[cfg_attr(
    not(any(windows, test)),
    expect(dead_code, reason = "only Windows has the installation")
)]
pub(crate) fn with(path: &str, folder: &str) -> Option<String> {
    if path.split(';').any(|entry| is(entry, folder)) {
        return None;
    }
    let between = if path.is_empty() || path.ends_with(';') {
        ""
    } else {
        ";"
    };
    Some(format!("{path}{between}{folder}"))
}

/// `path` without `folder`; none when it is not there.
#[cfg_attr(
    not(any(windows, test)),
    expect(dead_code, reason = "only Windows has the installation")
)]
pub(crate) fn without(path: &str, folder: &str) -> Option<String> {
    let entries: Vec<&str> = path.split(';').collect();
    let kept: Vec<&str> = entries
        .iter()
        .copied()
        .filter(|entry| !is(entry, folder))
        .collect();
    (kept.len() < entries.len()).then(|| kept.join(";"))
}

/// Whether `entry` names `folder`, as people write one there: in any case, in quotes, with a backslash at its end.
fn is(entry: &str, folder: &str) -> bool {
    let bare = |name: &str| {
        name.trim()
            .trim_matches('"')
            .trim_end_matches('\\')
            .to_lowercase()
    };
    bare(entry) == bare(folder)
}

#[cfg(test)]
mod tests {
    use super::*;

    const BURROW: &str = r"C:\Program Files\Burrow";

    #[test]
    fn a_folder_goes_behind_what_is_there() {
        assert_eq!(
            with(r"%SystemRoot%\system32;C:\tools", BURROW).as_deref(),
            Some(r"%SystemRoot%\system32;C:\tools;C:\Program Files\Burrow")
        );
        assert_eq!(
            with(r"C:\tools;", BURROW).as_deref(),
            Some(r"C:\tools;C:\Program Files\Burrow")
        );
        assert_eq!(with("", BURROW).as_deref(), Some(BURROW));
    }

    #[test]
    fn a_folder_that_is_there_is_not_put_there_again() {
        for there in [
            r"C:\Program Files\Burrow",
            r"c:\program files\burrow\;C:\tools",
            r#"C:\tools;"C:\Program Files\Burrow""#,
        ] {
            assert_eq!(with(there, BURROW), None, "{there}");
        }
    }

    #[test]
    fn taking_a_folder_out_leaves_the_rest_to_the_letter() {
        assert_eq!(
            without(
                r"%SystemRoot%;;C:\Program Files\Burrow\; C:\My Tools ;",
                BURROW
            )
            .as_deref(),
            Some(r"%SystemRoot%;; C:\My Tools ;")
        );
        assert_eq!(without(BURROW, BURROW).as_deref(), Some(""));
        assert_eq!(without(r"C:\Program Files\Burrow 1", BURROW), None);
    }

    #[test]
    fn put_there_and_taken_out_it_is_as_before() {
        for path in ["", r"C:\tools", r"%SystemRoot%\system32;C:\tools"] {
            let there = with(path, BURROW).expect("it was not there");
            assert_eq!(without(&there, BURROW).as_deref(), Some(path));
        }
    }
}
