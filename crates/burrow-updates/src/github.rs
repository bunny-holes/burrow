//! Only the release number comes from the index. Build every download URL here and authenticate the exact
//! filename (version and target included) and SHA-256 before the system unpacks anything.

use std::path::Path;
use std::time::Duration;

use aws_lc_rs::digest::{Context, SHA256};
use aws_lc_rs::signature::{ED25519, UnparsedPublicKey};
use burrow_app::port::updates::{Channel, Error, Release};
use reqwest::{Client, Response, StatusCode, redirect};
use semver::Version;
use serde::Deserialize;
use tokio::fs::File;
use tokio::io::AsyncWriteExt as _;

const INDEX: &str = "https://api.github.com/repos/bunny-holes/burrow/releases?per_page=100";
const DOWNLOAD: &str = "https://github.com/bunny-holes/burrow/releases/download";
const MAX_PACKAGE: u64 = 256 << 20;

pub(super) fn parse(version: &str) -> Option<Release> {
    let parsed = Version::parse(version).ok()?;
    let channel = if parsed.pre.is_empty() {
        Channel::Stable
    } else {
        Channel::Preview(parsed.pre.as_str().strip_prefix("next.")?.parse().ok()?)
    };
    let release = Release {
        version: [parsed.major, parsed.minor, parsed.patch],
        channel,
    };
    (number(release) == version).then_some(release)
}

pub(super) fn number(release: Release) -> String {
    let [major, minor, patch] = release.version;
    match release.channel {
        Channel::Stable => format!("{major}.{minor}.{patch}"),
        Channel::Preview(n) => format!("{major}.{minor}.{patch}-next.{n}"),
    }
}

fn filename(version: &str) -> String {
    #[cfg(target_os = "macos")]
    let package = "macos-arm64.zip";
    #[cfg(windows)]
    let package = "windows-x64.exe";
    format!("burrow-{version}-{package}")
}

#[derive(Deserialize)]
struct Published {
    draft: bool,
    prerelease: bool,
    tag_name: String,
    assets: Vec<Asset>,
}

#[derive(Deserialize)]
struct Asset {
    name: String,
    state: String,
    size: u64,
}

impl Published {
    fn package(&self) -> Option<Release> {
        let version = self.tag_name.strip_prefix('v')?;
        let release = parse(version)?;
        let has = |name: &str, limit| {
            self.assets.iter().any(|asset| {
                asset.name == name && asset.state == "uploaded" && (1..=limit).contains(&asset.size)
            })
        };
        (!self.draft
            && self.prerelease == matches!(release.channel, Channel::Preview(_))
            && has(&filename(version), MAX_PACKAGE)
            && has("sums.txt", 1024))
        .then_some(release)
    }
}

fn client() -> Result<Client, Error> {
    Client::builder()
        .https_only(true)
        .user_agent(concat!("Burrow/", env!("CARGO_PKG_VERSION")))
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(180))
        .referer(false)
        .redirect(redirect::Policy::custom(|attempt| {
            let url = attempt.url();
            if attempt.previous().len() <= 3
                && url.port_or_known_default() == Some(443)
                && matches!(
                    url.host_str(),
                    Some(
                        "release-assets.githubusercontent.com"
                            | "objects.githubusercontent.com"
                            | "github.com"
                    )
                )
            {
                attempt.follow()
            } else {
                attempt.stop()
            }
        }))
        .build()
        .map_err(|_| Error::Download)
}

async fn get(client: &Client, url: &str, limit: u64) -> Result<Response, Error> {
    let response = client.get(url).send().await.map_err(|_| Error::Download)?;
    if response.status() != StatusCode::OK || response.content_length().is_some_and(|n| n > limit) {
        return Err(Error::Download);
    }
    Ok(response)
}

async fn read(client: &Client, url: &str, limit: usize) -> Result<Vec<u8>, Error> {
    let mut response = get(client, url, limit as u64).await?;
    let mut data = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|_| Error::Download)? {
        if chunk.len() > limit - data.len() {
            return Err(Error::Invalid);
        }
        data.extend_from_slice(&chunk);
    }
    Ok(data)
}

pub(super) async fn list() -> Result<Vec<Release>, Error> {
    let data = read(&client()?, INDEX, 4 << 20).await?;
    let releases: Vec<Published> = serde_json::from_slice(&data).map_err(|_| Error::Invalid)?;
    Ok(releases.iter().filter_map(Published::package).collect())
}

/// The signature covers the entire checksum list. Pick exactly one line for this version and target.
fn verified_digest(key: &[u8; 32], sums: &[u8], name: &str) -> Result<[u8; 32], Error> {
    let text = std::str::from_utf8(sums).map_err(|_| Error::Invalid)?;
    let (lines, signature) = text.split_once("# ed25519 ").ok_or(Error::Invalid)?;
    let signature = signature.strip_suffix('\n').ok_or(Error::Invalid)?;
    let mut bytes = [0; 64];
    hex::decode_to_slice(signature, &mut bytes).map_err(|_| Error::Invalid)?;
    UnparsedPublicKey::new(&ED25519, key)
        .verify(lines.as_bytes(), &bytes)
        .map_err(|_| Error::Invalid)?;
    let suffix = format!("  {name}");
    let mut matching = lines.lines().filter_map(|line| line.strip_suffix(&suffix));
    let digest = matching.next().ok_or(Error::Invalid)?;
    if matching.next().is_some() || !lines.ends_with('\n') {
        return Err(Error::Invalid);
    }
    let mut expected = [0; 32];
    hex::decode_to_slice(digest, &mut expected).map_err(|_| Error::Invalid)?;
    Ok(expected)
}

pub(super) async fn download(release: Release, key: &[u8; 32], path: &Path) -> Result<(), Error> {
    let client = client()?;
    let version = number(release);
    let url = format!("{DOWNLOAD}/v{version}");
    let name = filename(&version);
    let sums = read(&client, &format!("{url}/sums.txt"), 1024).await?;
    let expected = verified_digest(key, &sums, &name)?;
    let mut response = get(&client, &format!("{url}/{name}"), MAX_PACKAGE).await?;
    let mut file = File::create_new(path).await.map_err(|_| Error::Install)?;
    let mut hash = Context::new(&SHA256);
    let mut remaining = MAX_PACKAGE;
    while let Some(chunk) = response.chunk().await.map_err(|_| Error::Download)? {
        remaining = remaining
            .checked_sub(chunk.len() as u64)
            .ok_or(Error::Invalid)?;
        hash.update(&chunk);
        file.write_all(&chunk).await.map_err(|_| Error::Install)?;
    }
    if hash.finish().as_ref() != expected {
        return Err(Error::Invalid);
    }
    file.flush().await.map_err(|_| Error::Install)
}

#[cfg(test)]
mod tests {
    use aws_lc_rs::signature::{Ed25519KeyPair, KeyPair as _};

    use super::*;

    #[test]
    fn automatic_updates_authenticate_the_version_target_and_digest_together() {
        let pair = Ed25519KeyPair::generate().expect("a test signing key");
        let key = pair.public_key().as_ref().try_into().expect("32 bytes");
        let name = filename("2.0.0-next.12");
        let line = format!(
            "{}  other.zip\n{}  {name}\n",
            "01".repeat(32),
            "ab".repeat(32)
        );
        let signature = hex::encode(pair.sign(line.as_bytes()).as_ref());
        let mut sums = format!("{line}# ed25519 {signature}\n").into_bytes();
        assert_eq!(verified_digest(&key, &sums, &name), Ok([0xab; 32]));
        assert_eq!(
            verified_digest(&key, &sums, &filename("2.0.0")),
            Err(Error::Invalid)
        );
        // Alter the other file's checksum. The signature covers both entries.
        sums[0] ^= 1;
        assert_eq!(verified_digest(&key, &sums, &name), Err(Error::Invalid));
    }
}
