//! Burrow's own pictures, which stand behind saseon's icons in the app's asset source: the marks of places. Any part of
//! saseon that takes an icon takes one of them by its path.

use std::borrow::Cow;

use saseon::assets::Assets;
use saseon::{AssetSource, Result, SharedString};

/// Each file by the path it is found at, under a folder of its own, so none meets one of saseon's.
macro_rules! marks {
    ($($name:literal),* $(,)?) => {
        [$((
            concat!("burrow/marks/", $name, ".svg"),
            include_bytes!(concat!("../../assets/marks/", $name, ".svg")).as_slice(),
        )),*]
    };
}

const FILES: [(&str, &[u8]); 13] = marks![
    "steps", "ears", "peak", "clover", "fort", "spruce", "mushroom", "kite", "wing", "crown",
    "plus", "moon", "outside",
];

struct Pictures;

impl AssetSource for Pictures {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        Ok(FILES
            .into_iter()
            .find(|(at, _)| *at == path)
            .map(|(_, bytes)| Cow::Borrowed(bytes)))
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        Ok(FILES
            .into_iter()
            .filter(|(at, _)| at.starts_with(path))
            .map(|(at, _)| SharedString::from(at))
            .collect())
    }
}

/// The asset source of the app: saseon's icons, with Burrow's own behind them.
pub fn assets() -> impl AssetSource {
    Assets::with(Pictures)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saseons_icons_and_burrows_marks_are_both_found() {
        let assets = assets();
        for path in ["icons/link.svg", "burrow/marks/ears.svg"] {
            let found = assets.load(path).expect("nothing is read from a disk");
            assert!(found.is_some(), "{path}");
        }
        let marks = assets
            .list("burrow/marks/")
            .expect("nothing is read from a disk");
        assert_eq!(marks.len(), FILES.len());
    }
}
