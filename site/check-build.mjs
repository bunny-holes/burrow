import { existsSync, readdirSync, readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import assert from "node:assert/strict";

const html = readdirSync("build", { recursive: true }).filter((path) => path.endsWith(".html"));
const docs = readdirSync("../docs").filter((name) => name.endsWith(".md"));
assert(docs.includes("README.md"), "Missing docs/README.md");
for (const page of [
  "index.html",
  "changelog/index.html",
  "concept/index.html",
  "download/index.html",
  ...docs.map((file) =>
    file === "README.md" ? "docs/index.html" : "docs/" + file.slice(0, -3) + "/index.html",
  ),
]) {
  assert(html.includes(page), "Missing " + page);
}
for (const path of html) {
  const page = readFileSync(join("build", path), "utf8");
  assert.match(page, /<html\b[^>]*\blang="en"/i, path);
  if (["index.html", "concept/index.html", "download/index.html"].includes(path))
    assert.doesNotMatch(page, /\p{Script=Hangul}/u, path);
  assert.doesNotMatch(page, /<script\b/i, path);
  assert.match(page, /<h1\b/i, path);
  assert.doesNotMatch(page, /href="(?!https:)[^"]*\.md"/i, path);
}

const home = readFileSync("build/index.html", "utf8");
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

const concept = readFileSync("build/concept/index.html", "utf8");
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
for (const title of notes) {
  assert(concept.includes(">" + title + "</h3>"), "Missing note " + title);
}

const downloads = readFileSync("build/download/index.html", "utf8");
const { stable, preview } = JSON.parse(readFileSync("../target/releases.json", "utf8"));
const assets = [...stable.assets, ...(preview?.assets ?? [])];
assert(assets.length);
const links = [...downloads.matchAll(/<a [^>]*href="([^"]+)"[^>]*>([^<]*)<\/a>/g)].filter(
  ([tag, url]) => tag.includes("data-asset") || url.includes("/releases/download/"),
);
assert.deepEqual(
  links.map(([, url, name]) => [url, name]).sort(([a], [b]) => a.localeCompare(b)),
  assets.map(({ url, name }) => [url, name]).sort(([a], [b]) => a.localeCompare(b)),
);
assert.equal(downloads.includes("No preview yet"), preview === null);
console.log(
  screens.length +
    " desk states, " +
    notes.length +
    " illustrated notes, " +
    assets.length +
    " release assets checked.",
);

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
