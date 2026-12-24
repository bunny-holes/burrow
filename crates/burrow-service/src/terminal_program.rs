//! Burrow for a terminal. The program is a window program, so a shell neither waits for it nor shows what it says. The
//! installation puts the same program beside it once more, marked as one for a console: `burrow` in a terminal finds
//! that one, as Windows looks for `.com` before `.exe`.

use std::ops::Range;

/// The header's field that says for which subsystem of Windows a program is, and its two values.
const SUBSYSTEM_AT: usize = 68;
const WINDOWS: u16 = 2;
const CONSOLE: u16 = 3;

/// Where the program says its PE header starts.
const PE_HEADER_AT: usize = 0x3C;
const PE_SIGNATURE: &[u8] = b"PE\0\0";
/// The COFF header between the signature and the optional header.
const COFF_HEADER: usize = 20;
/// The optional header's magic number, for 32 and for 64 bits. The subsystem is at the same place in both.
const OPTIONAL_HEADERS: [u16; 2] = [0x10B, 0x20B];

/// `program`, a window program of Windows, marked as one for a console. None when it is not a window program.
#[cfg_attr(
    not(any(windows, test)),
    expect(dead_code, reason = "only Windows has the installation")
)]
pub(crate) fn for_a_terminal(program: &[u8]) -> Option<Vec<u8>> {
    let field = subsystem(program)?;
    if u16_at(program, field.start)? != WINDOWS {
        return None;
    }
    let mut marked = program.to_vec();
    marked
        .get_mut(field)?
        .copy_from_slice(&CONSOLE.to_le_bytes());
    Some(marked)
}

/// Where `program` keeps its subsystem.
fn subsystem(program: &[u8]) -> Option<Range<usize>> {
    let start = program.get(PE_HEADER_AT..PE_HEADER_AT + 4)?;
    let header = usize::try_from(u32::from_le_bytes(start.try_into().ok()?)).ok()?;
    let optional = header.checked_add(PE_SIGNATURE.len() + COFF_HEADER)?;
    let whole = program.starts_with(b"MZ")
        && program.get(header..)?.starts_with(PE_SIGNATURE)
        && OPTIONAL_HEADERS.contains(&u16_at(program, optional)?);
    let field = optional + SUBSYSTEM_AT;
    whole.then(|| field..field + 2)
}

fn u16_at(program: &[u8], at: usize) -> Option<u16> {
    let bytes = program.get(at..at.checked_add(2)?)?;
    Some(u16::from_le_bytes(bytes.try_into().ok()?))
}

#[cfg(test)]
mod tests {
    use super::*;

    const HEADER: usize = 0x80;

    /// As much of a program as the mark reads: its start, and a header for `subsystem`.
    fn program(magic: u16, subsystem: u16) -> Vec<u8> {
        let mut program = vec![0xCC; 0x200];
        program[..2].copy_from_slice(b"MZ");
        let start = u32::try_from(HEADER).expect("a small number");
        program[PE_HEADER_AT..PE_HEADER_AT + 4].copy_from_slice(&start.to_le_bytes());
        program[HEADER..HEADER + 4].copy_from_slice(PE_SIGNATURE);
        program[HEADER + 24..HEADER + 26].copy_from_slice(&magic.to_le_bytes());
        program[HEADER + 92..HEADER + 94].copy_from_slice(&subsystem.to_le_bytes());
        program
    }

    #[test]
    fn a_window_program_is_marked_and_nothing_else_of_it_changes() {
        for magic in OPTIONAL_HEADERS {
            assert_eq!(
                for_a_terminal(&program(magic, WINDOWS)),
                Some(program(magic, CONSOLE))
            );
        }
    }

    #[test]
    fn anything_but_a_window_program_is_left() {
        let mut no_signature = program(0x20B, WINDOWS);
        no_signature[HEADER] = b'N';
        let mut header_outside = program(0x20B, WINDOWS);
        header_outside[PE_HEADER_AT..PE_HEADER_AT + 4].copy_from_slice(&u32::MAX.to_le_bytes());
        for other in [
            program(0x20B, CONSOLE),
            program(0x107, WINDOWS),
            no_signature,
            header_outside,
            program(0x20B, WINDOWS)[..HEADER + 90].to_vec(),
            b"#!/bin/sh\n".to_vec(),
            Vec::new(),
        ] {
            assert_eq!(for_a_terminal(&other), None);
        }
    }

    /// The program these tests run in is one for a console, as Windows itself reads it.
    #[cfg(windows)]
    #[test]
    fn the_field_is_where_a_real_program_has_it() {
        let this = std::env::current_exe().expect("this program has a path");
        let program = std::fs::read(this).expect("it can be read");

        let field = subsystem(&program).expect("it is a program");

        assert_eq!(u16_at(&program, field.start), Some(CONSOLE));
    }
}
