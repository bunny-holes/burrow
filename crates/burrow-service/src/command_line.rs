//! The command line Windows hands a new process, which it splits back into its arguments.

/// `program` in quotes, then each argument, quoted the way Windows programs split their command line back: an argument
/// with a space, a tab or a quote in it, or an empty one, is quoted, its quotes escaped, and the backslashes before
/// a quote or the closing quote doubled.
pub fn command_line(program: &str, arguments: &[&str]) -> String {
    let mut line = format!("\"{program}\"");
    for argument in arguments {
        line.push(' ');
        push_argument(&mut line, argument);
    }
    line
}

/// Whether this command line runs `program`. Windows gives back the one it was handed: the program in quotes or, where it
/// has no space, as it is.
#[cfg_attr(
    not(any(windows, test)),
    expect(dead_code, reason = "only Windows has the service")
)]
pub(crate) fn runs(line: &str, program: &str) -> bool {
    [command_line(program, &[]).as_str(), program]
        .into_iter()
        .filter_map(|start| line.strip_prefix(start))
        .any(|arguments| arguments.is_empty() || arguments.starts_with(' '))
}

fn push_argument(line: &mut String, argument: &str) {
    if !argument.is_empty() && !argument.contains([' ', '\t', '\n', '"']) {
        line.push_str(argument);
        return;
    }
    line.push('"');
    let mut backslashes = 0;
    for character in argument.chars() {
        match character {
            '\\' => backslashes += 1,
            '"' => {
                push_backslashes(line, backslashes * 2 + 1);
                backslashes = 0;
                line.push('"');
            }
            _ => {
                push_backslashes(line, backslashes);
                backslashes = 0;
                line.push(character);
            }
        }
    }
    push_backslashes(line, backslashes * 2);
    line.push('"');
}

fn push_backslashes(line: &mut String, count: usize) {
    line.extend(std::iter::repeat_n('\\', count));
}

#[cfg(test)]
mod tests {
    use super::{command_line, runs};

    #[test]
    fn a_command_line_runs_the_program_it_starts_with() {
        let program = r"C:\Program Files\Burrow\burrow.exe";
        let run = ["service", "run"];

        assert!(runs(&command_line(program, &run), program));
        assert!(runs(program, program));
        assert!(runs(r"D:\burrow.exe service run", r"D:\burrow.exe"));
        for other in [
            command_line(r"C:\Program Files\Burrow 1\burrow.exe", &run),
            command_line(r"D:\burrow.exe", &run),
            format!("{program}.old service run"),
        ] {
            assert!(!runs(&other, program), "{other}");
        }
    }

    #[test]
    fn the_program_is_quoted_and_plain_arguments_are_not() {
        assert_eq!(
            command_line(r"C:\Program Files\Burrow\burrow.exe", &["service", "core"]),
            r#""C:\Program Files\Burrow\burrow.exe" service core"#
        );
    }

    #[test]
    fn an_argument_with_a_space_or_nothing_in_it_is_quoted() {
        assert_eq!(command_line("p", &["a b", ""]), r#""p" "a b" """#);
    }

    #[test]
    fn quotes_are_escaped_and_backslashes_before_them_doubled() {
        assert_eq!(command_line("p", &[r#"say "hi""#]), r#""p" "say \"hi\"""#);
        assert_eq!(command_line("p", &[r#"a\"b"#]), r#""p" "a\\\"b""#);
        assert_eq!(command_line("p", &[r"C:\a b\"]), r#""p" "C:\a b\\""#);
    }

    #[test]
    fn backslashes_not_before_a_quote_stay_as_they_are() {
        assert_eq!(command_line("p", &[r"C:\a\b"]), r#""p" C:\a\b"#);
        assert_eq!(command_line("p", &[r"C:\a b\c"]), r#""p" "C:\a b\c""#);
    }
}
