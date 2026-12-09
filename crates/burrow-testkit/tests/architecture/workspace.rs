//! What the rules read: each workspace crate's manifest, as Cargo sees it, and the source files of `burrow-ui`.

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::Context as _;
use cargo_metadata::{DependencyKind, MetadataCommand};

pub(crate) struct Workspace {
    pub(crate) crates: Vec<Crate>,
    /// Every `.rs` file under `burrow-ui/src`, sorted by path. Empty when the workspace has no `burrow-ui`.
    pub(crate) ui_sources: Vec<SourceFile>,
}

pub(crate) struct SourceFile {
    /// The path from the workspace root, with `/` between its parts.
    pub(crate) path: String,
    /// The path parts below the crate's `src`, the file name last.
    pub(crate) in_src: Vec<String>,
    pub(crate) text: String,
}

pub(crate) struct Crate {
    pub(crate) name: String,
    /// The manifest's path from the workspace root, as a violation names it.
    pub(crate) manifest: String,
    pub(crate) manifest_text: String,
    pub(crate) dependencies: Vec<Dependency>,
    pub(crate) lints_inherited: bool,
}

pub(crate) struct Dependency {
    /// The package name.
    pub(crate) name: String,
    /// The key the manifest writes it under: the rename, if there is one.
    pub(crate) key: String,
    pub(crate) kind: Kind,
    /// Whether it is a crate of this workspace.
    pub(crate) internal: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    Normal,
    Dev,
    Build,
}

impl Kind {
    pub(crate) fn table(self) -> &'static str {
        match self {
            Self::Normal => "dependencies",
            Self::Dev => "dev-dependencies",
            Self::Build => "build-dependencies",
        }
    }
}

impl Workspace {
    pub(crate) fn read(manifest: &Path) -> anyhow::Result<Self> {
        // No dependency resolution: the rules only read what the manifests declare, so no network is needed.
        let metadata = MetadataCommand::new()
            .manifest_path(manifest)
            .no_deps()
            .exec()?;
        let root = metadata.workspace_root.as_std_path();
        let members = metadata.workspace_packages();
        let names: Vec<String> = members.iter().map(|p| p.name.to_string()).collect();
        let ui_sources = members
            .iter()
            .find(|package| package.name.as_str() == "burrow-ui")
            .map(|package| read_sources(package.manifest_path.as_std_path(), root))
            .transpose()?
            .unwrap_or_default();
        let crates = members
            .iter()
            .map(|package| {
                let path = package.manifest_path.as_std_path();
                let manifest_text = fs::read_to_string(path)
                    .with_context(|| format!("reading {}", path.display()))?;
                let manifest: toml::Table = manifest_text
                    .parse()
                    .with_context(|| format!("parsing {}", path.display()))?;
                let dependencies = package
                    .dependencies
                    .iter()
                    .map(|d| Dependency {
                        name: d.name.clone(),
                        key: d.rename.clone().unwrap_or_else(|| d.name.clone()),
                        kind: match d.kind {
                            DependencyKind::Development => Kind::Dev,
                            DependencyKind::Build => Kind::Build,
                            _ => Kind::Normal,
                        },
                        internal: names.contains(&d.name),
                    })
                    .collect();
                Ok(Crate {
                    name: package.name.to_string(),
                    manifest: relative(path, root),
                    manifest_text,
                    dependencies,
                    lints_inherited: inherits_lints(&manifest),
                })
            })
            .collect::<anyhow::Result<_>>()?;
        Ok(Self { crates, ui_sources })
    }
}

/// Every `.rs` file under the `src` next to `manifest`, sorted by path so a report reads the same on every OS.
fn read_sources(manifest: &Path, root: &Path) -> anyhow::Result<Vec<SourceFile>> {
    let src = manifest
        .parent()
        .context("a manifest has a parent directory")?
        .join("src");
    let mut paths = Vec::new();
    collect_rust_files(&src, &mut paths)?;
    let mut sources = paths
        .iter()
        .map(|path| {
            let text =
                fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
            let below_src = relative(path, &src);
            Ok(SourceFile {
                path: relative(path, root),
                in_src: below_src.split('/').map(str::to_owned).collect(),
                text,
            })
        })
        .collect::<anyhow::Result<Vec<_>>>()?;
    sources.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(sources)
}

fn collect_rust_files(dir: &Path, found: &mut Vec<PathBuf>) -> anyhow::Result<()> {
    for entry in fs::read_dir(dir).with_context(|| format!("listing {}", dir.display()))? {
        let entry = entry?;
        let path = entry.path();
        // `file_type` does not follow links, so a link is neither read nor walked.
        let kind = entry.file_type()?;
        if kind.is_dir() {
            collect_rust_files(&path, found)?;
        } else if kind.is_file() && path.extension().is_some_and(|ext| ext == "rs") {
            found.push(path);
        }
    }
    Ok(())
}

/// A path from the workspace root with `/` between its parts on every OS, so a report reads the same everywhere.
fn relative(path: &Path, root: &Path) -> String {
    let parts: Vec<String> = path
        .strip_prefix(root)
        .unwrap_or(path)
        .components()
        .map(|part| part.as_os_str().to_string_lossy().into_owned())
        .collect();
    parts.join("/")
}

fn inherits_lints(manifest: &toml::Table) -> bool {
    manifest
        .get("lints")
        .and_then(|lints| lints.get("workspace"))
        .and_then(toml::Value::as_bool)
        == Some(true)
}

impl Crate {
    /// The line that declares a dependency, so a violation points at it. The first line when it cannot be found.
    pub(crate) fn line_of(&self, dependency: &Dependency) -> usize {
        let table = dependency.kind.table();
        let key = dependency.key.as_str();
        let mut in_table = false;
        for (index, line) in self.manifest_text.lines().enumerate() {
            let line = line.trim();
            if let Some(header) = line.strip_prefix('[').and_then(|h| h.strip_suffix(']')) {
                let own = format!("{table}.{key}");
                if header == own || header.ends_with(&format!(".{own}")) {
                    return index + 1;
                }
                in_table = header == table || header.ends_with(&format!(".{table}"));
            } else if in_table
                && line
                    .strip_prefix(key)
                    .is_some_and(|rest| rest.trim_start().starts_with(['=', '.']))
            {
                return index + 1;
            }
        }
        1
    }

    /// The line of the `[lints]` table, or the first line when there is none.
    pub(crate) fn lints_line(&self) -> usize {
        self.manifest_text
            .lines()
            .position(|line| line.trim() == "[lints]")
            .map_or(1, |index| index + 1)
    }
}
