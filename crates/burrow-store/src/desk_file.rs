//! The shape of `desk.toml`: every place with its desk. It is a claim like any file: what does not fit is left out,
//! never believed.

use std::net::IpAddr;
use std::path::Path;

use burrow_app::port::store::Error;
use burrow_domain::{
    Arranger, Cell, Computer, ComputerId, ComputerName, KeptPlace, KeptPlaces, KeptWay, Mark,
    NetworkId, Os, PlaceName, Placed, PortNumber, TailscaleAddresses, TailscaleWay,
};
use serde::{Deserialize, Serialize};

const HEADER: &str = "# The places of this computer, each with its desk: the other computers and their cells. A computer here is trusted: it is
# known by its id, the fingerprint of its key. A network is known by a hash only this computer can make. Under tailscale is
# where a computer said it answers over Tailscale. Burrow writes this file whole each time any of it changes.

";

#[derive(Serialize, Deserialize)]
struct DeskFile {
    /// The one desk a build before places kept, this computer among the others.
    #[serde(default, rename = "computer", skip_serializing_if = "Vec::is_empty")]
    without_a_place: Vec<PlacedEntry>,
    #[serde(default, rename = "place", skip_serializing_if = "Vec::is_empty")]
    places: Vec<PlaceEntry>,
    /// Computers trusted that stand on no desk, since their place was forgotten.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    unplaced: Vec<ComputerEntry>,
    /// Where the computers above answer over Tailscale.
    #[serde(default, rename = "tailscale", skip_serializing_if = "Vec::is_empty")]
    ways: Vec<WayEntry>,
}

/// Where one computer answers over Tailscale.
#[derive(Serialize, Deserialize)]
struct WayEntry {
    id: String,
    #[serde(default)]
    addresses: Vec<String>,
    #[serde(default)]
    port: u16,
}

/// One place.
#[derive(Serialize, Deserialize)]
struct PlaceEntry {
    #[serde(default)]
    name: String,
    #[serde(default)]
    mark: String,
    #[serde(default)]
    networks: Vec<String>,
    #[serde(default, rename = "computer", skip_serializing_if = "Vec::is_empty")]
    computers: Vec<PlacedEntry>,
}

#[derive(Serialize, Deserialize)]
struct ComputerEntry {
    id: String,
    name: String,
    os: String,
}

#[derive(Serialize, Deserialize)]
struct PlacedEntry {
    #[serde(flatten)]
    computer: ComputerEntry,
    column: u8,
    row: u8,
    /// `"it"` when the computer arranges the two itself (`Arranger::Other`). Left out when this computer does.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    arranged_by: Option<String>,
}

/// The text of the file that keeps `places`.
pub(crate) fn write(places: &KeptPlaces, path: &Path) -> Result<String, Error> {
    let file = DeskFile {
        without_a_place: places
            .desk_without_a_place
            .iter()
            .map(placed_entry)
            .collect(),
        places: places.places.iter().map(place_entry).collect(),
        unplaced: places.unplaced.iter().map(computer_entry).collect(),
        ways: places.ways.iter().map(way_entry).collect(),
    };
    let body = toml::to_string(&file)
        .map_err(|error| Error::Failed(format!("{}: {error}", path.display())))?;
    Ok(format!("{HEADER}{body}"))
}

/// The places the text of the file keeps. What is not TOML of this shape is an error; a place, a network or a computer
/// in it that cannot be one is left out.
pub(crate) fn read(text: &str, path: &Path) -> Result<KeptPlaces, Error> {
    let file: DeskFile = toml::from_str(text)
        .map_err(|error| Error::Failed(format!("{}: {error}", path.display())))?;
    Ok(KeptPlaces {
        places: file.places.iter().filter_map(kept_place).collect(),
        unplaced: file.unplaced.iter().filter_map(computer).collect(),
        desk_without_a_place: file.without_a_place.iter().filter_map(placed).collect(),
        ways: file.ways.iter().filter_map(way).collect(),
    })
}

fn way_entry(kept: &KeptWay) -> WayEntry {
    let addresses = kept.way.addresses.iter();
    WayEntry {
        id: kept.computer.as_str().to_owned(),
        addresses: addresses.map(|address| address.to_string()).collect(),
        port: kept.way.port.get(),
    }
}

fn way(entry: &WayEntry) -> Option<KeptWay> {
    let addresses = entry.addresses.iter();
    let addresses = addresses.filter_map(|address| address.parse::<IpAddr>().ok());
    let way = ComputerId::from_claim(&entry.id)
        .zip(TailscaleAddresses::from_claim(addresses))
        .zip(PortNumber::new(entry.port));
    let Some(((computer, addresses), port)) = way else {
        tracing::warn!("a way over Tailscale in the kept places was left out");
        return None;
    };
    Some(KeptWay {
        computer,
        way: TailscaleWay { addresses, port },
    })
}

fn place_entry(place: &KeptPlace) -> PlaceEntry {
    PlaceEntry {
        name: place.name.to_string(),
        mark: place.mark.to_string(),
        networks: place.networks.iter().map(NetworkId::to_string).collect(),
        computers: place.computers.iter().map(placed_entry).collect(),
    }
}

fn kept_place(entry: &PlaceEntry) -> Option<KeptPlace> {
    // The name is the user's own, so it is not logged.
    let Some(name) = PlaceName::from_typed(&entry.name) else {
        tracing::warn!("a place without a name in the kept places was left out");
        return None;
    };
    Some(KeptPlace {
        name,
        // A mark this version does not know is from a newer Burrow, or a hand-edited file: the first free one does.
        mark: Mark::from_name(&entry.mark).unwrap_or(Mark::next(&[])),
        networks: entry
            .networks
            .iter()
            .filter_map(|network| NetworkId::from_hex(network))
            .collect(),
        computers: entry.computers.iter().filter_map(placed).collect(),
    })
}

fn computer_entry(computer: &Computer) -> ComputerEntry {
    ComputerEntry {
        id: computer.id.as_str().to_owned(),
        name: computer.name.as_str().to_owned(),
        os: os_name(computer.os).to_owned(),
    }
}

fn computer(entry: &ComputerEntry) -> Option<Computer> {
    // Neither the id nor the name is logged: a name is the user's own and an id is a fingerprint.
    let Some(id) = ComputerId::from_claim(&entry.id) else {
        tracing::warn!("a computer in the kept places was left out");
        return None;
    };
    Some(Computer {
        id,
        name: ComputerName::from_claim(&entry.name).unwrap_or_else(ComputerName::unnamed),
        os: os_from_name(&entry.os),
    })
}

fn placed_entry(placed: &Placed) -> PlacedEntry {
    PlacedEntry {
        computer: computer_entry(&placed.computer),
        column: placed.cell.column(),
        row: placed.cell.row(),
        arranged_by: match placed.arranger {
            Arranger::ThisComputer => None,
            Arranger::Other => Some(ARRANGED_BY_IT.to_owned()),
        },
    }
}

fn placed(entry: &PlacedEntry) -> Option<Placed> {
    let computer = computer(&entry.computer)?;
    let Some(cell) = Cell::new(entry.column, entry.row) else {
        tracing::warn!("a computer in a cell off the board was left out of the kept places");
        return None;
    };
    Some(Placed {
        computer,
        cell,
        arranger: arranger_from(entry.arranged_by.as_deref()),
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
