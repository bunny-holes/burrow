import { en, ko } from "./check-messages.mjs";
import { existsSync, readdirSync, readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import assert from "node:assert/strict";

const html = readdirSync("build", { recursive: true }).filter((path) => path.endsWith(".html"));
const docs = readdirSync("../docs").filter((name) => name.endsWith(".md"));
assert(docs.includes("README.md"), "Missing docs/README.md");
const pages = [
  "index.html",
  "changelog/index.html",
  "concept/index.html",
  "download/index.html",
  ...docs.map((file) =>
    file === "README.md" ? "docs/index.html" : "docs/" + file.slice(0, -3) + "/index.html",
  ),
];
assert.deepEqual(new Set(html), new Set(pages.flatMap((path) => [path, "ko/" + path])));
assert.deepEqual(
  new Set(docs),
  new Set(readdirSync("../docs/ko").filter((name) => name.endsWith(".md"))),
);
for (const path of html) {
  const page = readFileSync(join("build", path), "utf8");
  const korean = path.startsWith("ko/");
  const locale = korean ? "ko" : "en";
  const other = korean ? "en" : "ko";
  const base = "/" + path.replace(/^ko\//, "").replace(/index\.html$/, "");
  const urls = { en: base, ko: "/ko" + base, "x-default": base };
  assert(page.includes('<html lang="' + locale + '"'), path);
  for (const [lang, url] of Object.entries(urls)) {
    assert(
      page.includes(
        '<link rel="alternate" hreflang="' + lang + '" href="https://burrow.xiyo.dev' + url + '"',
      ),
      path + " " + lang,
    );
  }
  assert(
    page.includes('<a href="' + urls[other] + '" lang="' + other + '" hreflang="' + other + '"'),
    "Missing language switch in " + path,
  );
  for (const [, href] of page.matchAll(/<a [^>]*href="(\/[^"]*)"/g)) {
    if (href === "/draft/" || href === urls[other]) continue;
    assert.equal(href.startsWith("/ko/"), korean, path + " → " + href);
    assert(html.includes(href.slice(1).split("#")[0] + "index.html"), href);
  }
  if (korean) {
    assert.match(page, /<title>[^<]*\p{Script=Hangul}/u, path);
    if (base === "/changelog/") assert(page.includes(ko.englishHistory));
    else assert.match(page, /<(?:h1|p)\b[^>]*>[^<]*\p{Script=Hangul}/u, path);
  } else {
    assert.doesNotMatch(page.replace(en.otherLanguage, ""), /\p{Script=Hangul}/u, path);
  }
  assert.doesNotMatch(page, /<script\b/i, path);
  assert.match(page, /<h1\b/i, path);
  assert.doesNotMatch(page, /href="(?!https:)[^"]*\.md"/i, path);
}

for (const [root, copy] of [
  ["build", en],
  ["build/ko", ko],
]) {
  const read = (path) => readFileSync(join(root, path, "index.html"), "utf8");
  const home = read("");
  for (const text of [
    copy.intro,
    copy.latestTitle,
    copy.placesTitle,
    copy.remoteTitle,
    copy.vncTitle,
    copy.inDevelopment,
    copy.featuresTitle,
    copy.screensTitle,
    copy.platformsTitle,
    copy.getBuild,
    copy.versions,
    copy.resources,
  ])
    assert(home.includes(text), text);
  assert(home.includes('id="burrow-desk"') && home.includes('id="pause-desk"'));
  assert(home.includes("prefers-reduced-motion"));
  assert(home.includes("animation-iteration-count: infinite"));
  assert(home.includes('rel="icon"'));
  assert.match(home, /data-anchor="deskline">[^<]*(?:<!--.*?-->)*<svg[^>]*viewBox=/);
  const screens = [...home.matchAll(/data-screen="(\w+)"([\s\S]*?)<\/details>/g)];
  assert.deepEqual(
    screens.map(([, name]) => name),
    ["paired", "alone", "waiting"],
  );
  for (const [, name, screen] of screens) {
    assert.match(screen, /data-anchor="board"/);
    assert.match(screen, /data-anchor="tray"/);
    assert.match(screen, /data-anchor="card-studio"/);
    assert.equal(screen.includes('data-anchor="card-desk"'), name !== "alone");
    assert.equal(/data-code=""[^>]*>\d{3} \d{3}</.test(screen), name === "waiting");
  }

  const concept = read("concept");
  assert(concept.includes(copy.conceptLabel));
  assert(concept.includes(copy.pairs));
  const original = readFileSync("../design/src/routes/+page.svelte", "utf8")
    .split("const notes = [")[1]
    .split("];")[0];
  const notes = [...readFileSync("../design/CONCEPT.md", "utf8").matchAll(/^### (.+)$/gm)].map(
    (m) => m[1],
  );
  assert(
    notes.length && notes.length === original.match(/^\s*\['/gm)?.length,
    "Every note needs a translation",
  );
  assert.deepEqual(
    [...concept.matchAll(/data-example="([^"]+)"/g)].map((m) => m[1]),
    notes,
  );
  const translated = readFileSync("../design/CONCEPT.ko.md", "utf8");
  const titles =
    copy === ko ? [...translated.matchAll(/^### (.+?) <!-- /gm)].map((m) => m[1]) : notes;
  assert.equal(titles.length, notes.length);
  for (const title of titles) {
    assert(concept.includes(">" + title + "</h3>"), "Missing note " + title);
  }

  const downloads = read("download");
  for (const text of [
    copy.sameBuild,
    copy.linuxFeatures,
    copy.buildTwo,
    copy.compile,
    "<code>cargo xtask dev</code>",
  ])
    assert(downloads.includes(text.replaceAll("&", "&amp;")), text);
  const { release } = JSON.parse(readFileSync("../target/releases.json", "utf8"));
  const assets = release === null ? [] : release.assets;
  if (release === null) {
    assert(!home.includes("/releases/download/"));
    assert(downloads.includes('href="#source"'));
    assert(!downloads.includes('id="open"'));
  } else {
    const hasWindows = release.tagName !== "v2.0.0-next.1";
    assert.equal(assets.length, hasWindows ? 3 : 2);
    if (hasWindows) {
      const exe = assets.find(({ name }) => name.endsWith("-windows-x64.exe"));
      assert(exe);
      for (const page of [home, downloads]) {
        assert(page.includes('href="' + exe.url + '"'));
        assert(page.includes(copy.downloadWindows));
      }
      assert(downloads.includes("Get-FileHash -Algorithm SHA256 " + exe.name));
      assert(downloads.includes(copy.windowsOpen));
    }
    const zip = assets.find(({ name }) => name.endsWith("-macos-arm64.zip"));
    assert(zip);
    for (const page of [home, downloads]) {
      assert(page.includes('href="' + zip.url + '"'));
      assert(page.includes(copy.downloadMac));
      if (release.tagName === "v2.0.0-next.1") assert(page.includes(copy.previewWarning));
    }
    for (const text of ["shasum -a 256 " + zip.name, copy.permissionsAgain, copy.noBuild])
      assert(downloads.includes(text), text);
    assert(downloads.includes(release.tagName));
    assert(downloads.includes(copy.unsigned.replaceAll("&", "&amp;")));
  }
  const links = [...downloads.matchAll(/<a [^>]*href="([^"]+)"[^>]*>([^<]*)<\/a>/g)].filter(
    ([tag, url]) => tag.includes("data-asset") || url.includes("/releases/download/"),
  );
  assert.deepEqual(
    links.map(([, url, name]) => [url, name]).sort(([a], [b]) => a.localeCompare(b)),
    assets
      .map(({ url, name }) => [
        url,
        name.endsWith(".zip")
          ? copy.downloadMac
          : name.endsWith(".exe")
            ? copy.downloadWindows
            : name,
      ])
      .sort(([a], [b]) => a.localeCompare(b)),
  );
  assert.equal(downloads.includes(copy.unavailable), release === null);
  console.log(
    root +
      " — " +
      screens.length +
      " desk states, " +
      notes.length +
      " illustrated notes, " +
      assets.length +
      " release assets checked.",
  );
}

// Vite can leave a missing font URL in CSS for the browser to resolve.
const layout = "src/routes/layout.css";
for (const [, font] of readFileSync(layout, "utf8").matchAll(/url\("([^"]+\.ttf)"\)/g)) {
  assert(existsSync(join(dirname(layout), font)), "Missing font " + font);
}

const components = readdirSync("src", { recursive: true }).filter((path) =>
  /\.(svelte|css)$/.test(path),
);
assert(components.length > 0);
for (const path of components) {
  const source = readFileSync(join("src", path), "utf8");
  assert.doesNotMatch(
    source,
    /#[\da-f]{3,8}\b|\b(?:rgba?|hsla?|hwb|(?:ok)?l(?:ab|ch)|color)\s*\(/i,
    path,
  );
  assert.doesNotMatch(
    source,
    /\b(?:bg|text|fill|stroke|border|decoration|ring|outline)-(?:white|black|(?:slate|gray|zinc|neutral|stone|red|orange|amber|yellow|lime|green|emerald|teal|cyan|sky|blue|indigo|violet|purple|fuchsia|pink|rose)-\d+)\b/,
    path,
  );
}
console.log(
  html.length +
    " script-free pages, " +
    docs.length +
    " docs, " +
    components.length +
    " component and CSS files checked.",
);
