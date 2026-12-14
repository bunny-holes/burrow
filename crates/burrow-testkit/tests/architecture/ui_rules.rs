//! The rules of `design/UI.md` that the source files of `burrow-ui` can answer. A file's place is read from its
//! path below `src`; its references are found by scanning the text, with no parser.

use crate::rules::{Rule, Violation};
use crate::workspace::SourceFile;

/// The layers, top to bottom: a layer may use only the layers after it.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Layer {
    App,
    Pages,
    Widgets,
    Features,
    Entities,
    Shared,
}

impl Layer {
    const ALL: [Self; 6] = [
        Self::App,
        Self::Pages,
        Self::Widgets,
        Self::Features,
        Self::Entities,
        Self::Shared,
    ];

    fn name(self) -> &'static str {
        match self {
            Self::App => "app",
            Self::Pages => "pages",
            Self::Widgets => "widgets",
            Self::Features => "features",
            Self::Entities => "entities",
            Self::Shared => "shared",
        }
    }

    fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|layer| layer.name() == name)
    }

    /// `app` and `shared` have segments straight below them, no slices.
    fn has_slices(self) -> bool {
        !matches!(self, Self::App | Self::Shared)
    }
}

/// Where a file sits in the crate, from its path below `src`.
struct Place {
    /// `None` for the crate root.
    layer: Option<Layer>,
    /// The slice the file is, or is inside.
    slice: Option<String>,
    /// The file that declares the slice itself, such as `pages/desk.rs`.
    is_slice_file: bool,
    is_view: bool,
    is_theme: bool,
}

fn place_of(file: &SourceFile) -> Place {
    let parts: Vec<&str> = file.in_src.iter().map(String::as_str).collect();
    let (first, rest) = parts.split_first().unwrap_or((&"", &[]));
    let layer = Layer::from_name(first.trim_end_matches(".rs"));
    let slice = layer
        .filter(|layer| layer.has_slices())
        .and(rest.first())
        .map(|name| name.trim_end_matches(".rs").to_owned());
    Place {
        layer,
        is_slice_file: slice.is_some() && rest.len() == 1,
        slice,
        is_view: file
            .in_src
            .last()
            .is_some_and(|name| name.ends_with("_view.rs")),
        is_theme: matches!(parts.as_slice(), ["shared", "theme.rs" | "theme", ..]),
    }
}

/// A use of `crate::<layer>`, or of `crate::<layer>::<name>`.
struct Reference {
    line: usize,
    layer: Layer,
    name: Option<String>,
}

pub(crate) fn check(files: &[SourceFile], read: &mut [usize], violations: &mut Vec<Violation>) {
    for file in files {
        let place = place_of(file);
        let mut reads = |rule: Rule| read[rule as usize] += 1;
        if let Some(layer) = place.layer {
            reads(Rule::LayerImportUpward);
            layer_imports(file, layer, violations);
        }
        if let (Some(layer), Some(slice)) = (place.layer, &place.slice) {
            reads(Rule::CrossSliceImport);
            cross_slice_imports(file, layer, slice, violations);
            if place.is_slice_file {
                reads(Rule::SegmentNotPrivate);
                visible_segments(file, layer, slice, violations);
            }
        }
        if place.is_view {
            reads(Rule::CoreInView);
            core_in_view(file, violations);
        }
        if !place.is_theme {
            reads(Rule::RawColorLiteral);
            raw_colours(file, violations);
        }
        reads(Rule::WindowFrameOutsideSaseon);
        window_frames(file, violations);
    }
}

fn layer_imports(file: &SourceFile, layer: Layer, violations: &mut Vec<Violation>) {
    for reference in references(&file.text).filter(|r| r.layer < layer) {
        violations.push(violation(
            Rule::LayerImportUpward,
            file,
            reference.line,
            format!(
                "{} may not use {}: a layer uses only the layers below it",
                layer.name(),
                reference.layer.name()
            ),
        ));
    }
}

fn cross_slice_imports(
    file: &SourceFile,
    layer: Layer,
    slice: &str,
    violations: &mut Vec<Violation>,
) {
    for reference in references(&file.text).filter(|r| r.layer == layer) {
        let Some(other) = reference.name.filter(|name| name != slice) else {
            continue;
        };
        violations.push(violation(
            Rule::CrossSliceImport,
            file,
            reference.line,
            format!(
                "{layer}::{slice} may not use {layer}::{other}: slices on one layer never use each other",
                layer = layer.name()
            ),
        ));
    }
}

fn visible_segments(file: &SourceFile, layer: Layer, slice: &str, violations: &mut Vec<Violation>) {
    for (line, text) in code_lines(&file.text) {
        let Some(segment) = visible_module(text) else {
            continue;
        };
        violations.push(violation(
            Rule::SegmentNotPrivate,
            file,
            line,
            format!(
                "{}::{slice} makes its segment `{segment}` visible: declare it `mod {segment};` and re-export what others need",
                layer.name()
            ),
        ));
    }
}

fn core_in_view(file: &SourceFile, violations: &mut Vec<Violation>) {
    for (line, text) in code_lines(&file.text) {
        let used = if words(text).any(|(_, word)| word == "burrow_app") {
            "burrow_app"
        } else if uses_api(text) {
            "api"
        } else {
            continue;
        };
        violations.push(violation(
            Rule::CoreInView,
            file,
            line,
            format!("a View draws from plain values: `{used}` belongs in its Screen"),
        ));
    }
}

const COLOUR_CONSTRUCTORS: [&str; 12] = [
    "rgb",
    "rgba",
    "hsla",
    "opaque_grey",
    "black",
    "white",
    "red",
    "green",
    "blue",
    "yellow",
    "transparent_black",
    "transparent_white",
];

fn raw_colours(file: &SourceFile, violations: &mut Vec<Violation>) {
    for (line, text) in code_lines(&file.text) {
        for (start, word) in words(text) {
            let before = &text[..start];
            let after = &text[start + word.len()..];
            let made = if COLOUR_CONSTRUCTORS.contains(&word)
                && after.starts_with('(')
                && !before.ends_with('.')
            {
                word.to_owned()
            } else if matches!(word, "Rgba" | "Hsla")
                && after.trim_start().starts_with('{')
                && !names_a_type(before)
            {
                format!("{word} {{ … }}")
            } else {
                continue;
            };
            violations.push(violation(
                Rule::RawColorLiteral,
                file,
                line,
                format!(
                    "`{made}` makes a colour outside the theme: use a token of crate::shared::theme"
                ),
            ));
        }
    }
}

/// What takes a window's system frame off and sets up the one the app draws. saseon's `window::open` does all of it.
const FRAME_SETUP: [&str; 4] = [
    "WindowDecorations",
    "WindowBackgroundAppearance",
    "app_owns_titlebar_drag",
    "setStyleMask",
];

fn window_frames(file: &SourceFile, violations: &mut Vec<Violation>) {
    for (line, text) in code_lines(&file.text) {
        for (_, word) in words(text).filter(|(_, word)| FRAME_SETUP.contains(word)) {
            violations.push(violation(
                Rule::WindowFrameOutsideSaseon,
                file,
                line,
                format!(
                    "`{word}` sets up the window's frame: open the window with saseon::window::open, which takes the system frame off"
                ),
            ));
        }
    }
}

/// Whether the text before `Hsla {` shows a type there (a return type, an `impl … for`), not a struct literal.
fn names_a_type(before: &str) -> bool {
    // A path in front, as in `-> gpui::Hsla {`, does not change what the text is.
    let before = before
        .trim_end_matches(|c| is_word_char(c) || c == ':')
        .trim_end();
    let last_word = before.rsplit(|c| !is_word_char(c)).next().unwrap_or("");
    before.ends_with("->")
        || ["for", "impl", "struct", "enum", "type", "trait", "as"].contains(&last_word)
}

/// The module name when the line declares one with a visibility: `pub mod`, `pub(crate) mod`, `pub(in …) mod`.
fn visible_module(line: &str) -> Option<&str> {
    let rest = line.trim_start().strip_prefix("pub")?;
    let rest = match rest.strip_prefix('(') {
        Some(scope) => scope.split_once(')')?.1,
        None if rest.starts_with(char::is_whitespace) => rest,
        None => return None,
    };
    let rest = rest.trim_start().strip_prefix("mod")?;
    rest.starts_with(char::is_whitespace)
        .then(|| split_word(rest.trim_start()).0)
}

/// Whether `api` is a path part on this line, as in `api::shelf_state` or `desk::api`.
fn uses_api(line: &str) -> bool {
    words(line).any(|(start, word)| {
        word == "api"
            && (line[start + word.len()..].starts_with("::") || line[..start].ends_with("::"))
    })
}

/// Every `crate::<layer>[::<name>]`, also inside a `use crate::{ … };` group that may span lines.
fn references(text: &str) -> impl Iterator<Item = Reference> {
    let mut found = Vec::new();
    let mut in_group = false;
    for (line, code) in code_lines(text) {
        if in_group {
            group_items(code, line, &mut found);
            in_group = !code.contains(';');
            continue;
        }
        for (start, word) in words(code).filter(|(_, word)| *word == "crate") {
            let Some(after) = code[start + word.len()..].strip_prefix("::") else {
                continue;
            };
            if let Some(group) = after.strip_prefix('{') {
                group_items(group, line, &mut found);
                in_group = !code.contains(';');
            } else {
                push_references(after, line, &mut found);
            }
        }
    }
    found.into_iter()
}

/// The items of a `use crate::{ … }` group that begin with a layer. Items nested deeper are not read.
fn group_items(text: &str, line: usize, found: &mut Vec<Reference>) {
    for (start, _) in words(text) {
        let starts_item =
            text[..start].trim_end().is_empty() || text[..start].trim_end().ends_with(['{', ',']);
        if !starts_item {
            continue;
        }
        push_references(&text[start..], line, found);
    }
}

fn push_references(path: &str, line: usize, found: &mut Vec<Reference>) {
    found.extend(
        path_references(path)
            .into_iter()
            .map(|(layer, name)| Reference { line, layer, name }),
    );
}

/// The layer, and the name after it, at the start of a path such as `pages::desk::api`. A group on the same line,
/// as in `pages::{desk, settings}`, gives one reference for each name.
fn path_references(path: &str) -> Vec<(Layer, Option<String>)> {
    let (layer, rest) = split_word(path);
    let Some(layer) = Layer::from_name(layer) else {
        return Vec::new();
    };
    let Some(after) = rest.strip_prefix("::") else {
        return vec![(layer, None)];
    };
    let Some(group) = after.strip_prefix('{') else {
        let name = Some(split_word(after).0.to_owned()).filter(|name| !name.is_empty());
        return vec![(layer, name)];
    };
    group
        .split('}')
        .next()
        .unwrap_or_default()
        .split(',')
        .map(|item| (layer, Some(split_word(item.trim_start()).0.to_owned())))
        .filter(|(_, name)| name.as_deref() != Some(""))
        .collect()
}

/// The lines that are not comments, numbered from 1. A trailing comment after code is not removed.
fn code_lines(text: &str) -> impl Iterator<Item = (usize, &str)> {
    text.lines()
        .enumerate()
        .filter(|(_, line)| !line.trim_start().starts_with("//"))
        .map(|(index, line)| (index + 1, line))
}

fn is_word_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// The word at the start of the text, and the rest.
fn split_word(text: &str) -> (&str, &str) {
    let end = text.find(|c| !is_word_char(c)).unwrap_or(text.len());
    text.split_at(end)
}

/// The words of a line with the byte offset each starts at.
fn words(line: &str) -> impl Iterator<Item = (usize, &str)> {
    let mut rest = line;
    let mut offset = 0;
    std::iter::from_fn(move || {
        let skipped = rest.find(is_word_char)?;
        let (word, after) = split_word(&rest[skipped..]);
        let start = offset + skipped;
        offset = start + word.len();
        rest = after;
        Some((start, word))
    })
}

fn violation(rule: Rule, file: &SourceFile, line: usize, message: String) -> Violation {
    Violation {
        rule,
        path: file.path.clone(),
        line,
        message,
    }
}
