//! `cargo xtask site`: checks and builds the homepage and the guides, with the draft at `/draft/`, into `target/site`,
//! and publishes them when asked.

use std::fs;
use std::path::{self, Path};

use anyhow::Context as _;

use crate::job::Job;
use crate::shell::{Cmd, Machine, say};

const REPOSITORY: &str = "bunny-holes/burrow";

/// From the frozen lockfiles. `site` draws parts of `design`, so both are installed before either is built.
const STEPS: [&[&str]; 5] = [
    &["pnpm", "--dir", "design", "install", "--frozen-lockfile"],
    &["pnpm", "--dir", "site", "install", "--frozen-lockfile"],
    &["pnpm", "--dir", "site", "check"],
    &["pnpm", "--dir", "site", "build"],
    &["pnpm", "--dir", "design", "build"],
];

/// Prefer GitHub's latest stable 2.x release. Show a numbered preview only until a stable build exists.
const NEWEST_RELEASE: &str = r#"
[.[] | select(
    ((.isPrerelease | not) and (.tagName | test("^v2[.][0-9]+[.][0-9]+$"))) or
    (.isPrerelease and (.tagName | test("^v2[.]0[.]0-next[.][0-9]+$")))
)] | sort_by([(.isPrerelease | not), .isLatest, .publishedAt]) | last | .tagName // empty
"#;

pub(crate) fn site(job: &Job, deploy: bool) -> anyhow::Result<()> {
    let here = Machine::ThisComputer;
    list_downloads(job)?;
    for step in STEPS {
        let step = Cmd::new(step.iter().copied());
        eprintln!("$ {step}");
        here.run(&step)?;
    }

    let site = job.folder().join("site");
    copy(Path::new("site/build"), &site)?;
    let draft = site.join("draft");
    fs::create_dir(&draft)?;
    fs::copy("design/build/index.html", draft.join("index.html"))
        .context("copying the built draft")?;
    let place = Path::new("target/site");
    job.publish(&site, place)?;
    say(path::absolute(place)?.display());

    if deploy {
        // `wrangler.jsonc` names `target/site` and where it goes.
        here.run(&Cmd::new(["vpx", "wrangler@4", "deploy"]))?;
    }
    Ok(())
}

/// Leaves what the download page lists in `target/releases.json`, where the build of the site reads it: the files of the
/// selected release, or null.
fn list_downloads(job: &Job) -> anyhow::Result<()> {
    let gh = |args: &[&str]| {
        let args = [&["gh", "release"], args, &["-R", REPOSITORY]].concat();
        Machine::ThisComputer.read(&Cmd::new(args))
    };
    let fields = "tagName,isPrerelease,isLatest,publishedAt";
    let newest = gh(&[
        "list",
        "--exclude-drafts",
        "--limit",
        "1000",
        "--json",
        fields,
        "--jq",
        NEWEST_RELEASE,
    ])?;
    let release = match newest.trim() {
        "" => "null".to_owned(),
        tag => gh(&[
            "view",
            tag,
            "--json",
            "tagName,publishedAt,isPrerelease,isDraft,assets",
            "--jq",
            "{tagName,publishedAt,isPrerelease,isDraft,assets:[.assets[]|{name,size,url,state}]}",
        ])?,
    };
    let list = job.folder().join("releases.json");
    fs::write(&list, format!("{{\"release\":{}}}\n", release.trim()))?;
    job.publish(&list, Path::new("target/releases.json"))
}

/// Copies the folder `from`, with everything in it, to `to`.
fn copy(from: &Path, to: &Path) -> anyhow::Result<()> {
    fs::create_dir(to)?;
    for entry in fs::read_dir(from).with_context(|| format!("reading {}", from.display()))? {
        let entry = entry?;
        let to = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy(&entry.path(), &to)?;
        } else {
            fs::copy(entry.path(), to)?;
        }
    }
    Ok(())
}
