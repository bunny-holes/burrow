//! The shape of `desk.toml`. It is a claim like any file: what does not fit is left out, never believed.

use std::path::Path;

use burrow_app::port::store::Error;
use burrow_domain::{Arranger, Cell, Computer, ComputerId, ComputerName, Os, Placed};
use serde::{Deserialize, Serialize};

const HEADER: &str = "# The computers on this desk and their cells, kept by Burrow. A computer here is trusted: it is known by its id, the
# fingerprint of its key. Burrow writes this file whole each time the desk changes.

";

#[derive(Serialize, Deserialize)]
struct DeskFile {
    #[serde(default, rename = "computer")]
    computers: Vec<KeptComputer>,
}

#[derive(Serialize, Deserialize)]
struct KeptComputer {
    id: String,
    name: String,
    os: String,
    column: u8,
    row: u8,
    /// `"it"` when the computer arranges the two itself (`Arranger::Other`). Left out when this computer does, as in a
    /// file an earlier build kept.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    arranged_by: Option<String>,
}

/// The text of the file that keeps `desk`.
pub(crate) fn write(desk: &[Placed], path: &Path) -> Result<String, Error> {
    let file = DeskFile {
        computers: desk.iter().map(kept).collect(),
    };
    let body = toml::to_string(&file)
        .map_err(|error| Error::Failed(format!("{}: {error}", path.display())))?;
    Ok(format!("{HEADER}{body}"))
}

/// The desk the text of the file keeps. What is not TOML of this shape is an error; a computer in it that cannot be one
/// is left out.
pub(crate) fn read(text: &str, path: &Path) -> Result<Vec<Placed>, Error> {
    let file: DeskFile = toml::from_str(text)
        .map_err(|error| Error::Failed(format!("{}: {error}", path.display())))?;
    Ok(file.computers.iter().filter_map(placed).collect())
}

fn kept(placed: &Placed) -> KeptComputer {
    KeptComputer {
        id: placed.computer.id.as_str().to_owned(),
        name: placed.computer.name.as_str().to_owned(),
        os: os_name(placed.computer.os).to_owned(),
        column: placed.cell.column(),
        row: placed.cell.row(),
        arranged_by: match placed.arranger {
            Arranger::ThisComputer => None,
            Arranger::Other => Some(ARRANGED_BY_IT.to_owned()),
        },
    }
}

fn placed(kept: &KeptComputer) -> Option<Placed> {
    // Neither the id nor the name is logged: a name is the user's own and an id is a fingerprint.
    let (Some(id), Some(cell)) = (
        ComputerId::from_claim(&kept.id),
        Cell::new(kept.column, kept.row),
    ) else {
        tracing::warn!("a computer in the kept desk was left out");
        return None;
    };
    Some(Placed {
        computer: Computer {
            id,
            name: ComputerName::from_claim(&kept.name).unwrap_or_else(ComputerName::unnamed),
            os: os_from_name(&kept.os),
        },
        cell,
        arranger: arranger_from(kept.arranged_by.as_deref()),
    })
}

const ARRANGED_BY_IT: &str = "it";

/// Anything but the word for the other computer leaves this one arranging: it can be moved here, and the other is told.
fn arranger_from(word: Option<&str>) -> Arranger {
    if word == Some(ARRANGED_BY_IT) {
        Arranger::Other
    } else {
        Arranger::ThisComputer
    }
}

fn os_name(os: Os) -> &'static str {
    match os {
        Os::Mac => "mac",
        Os::Windows => "windows",
        Os::Linux => "linux",
        Os::Other => "other",
    }
}

/// A name this version does not know is from a newer Burrow, or a hand-edited file.
fn os_from_name(name: &str) -> Os {
    match name {
        "mac" => Os::Mac,
        "windows" => Os::Windows,
        "linux" => Os::Linux,
        _ => Os::Other,
    }
}
