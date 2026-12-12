import { existsSync, readdirSync, readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import assert from "node:assert/strict";

const html = readdirSync("build", { recursive: true }).filter((path) => path.endsWith(".html"));
const docs = readdirSync("../docs").filter((name) => name.endsWith(".md"));
assert(docs.includes("README.md"), "Missing docs/README.md");
for (const page of [
  "index.html",
  "changelog/index.html",
  ...docs.map((file) =>
    file === "README.md" ? "docs/index.html" : "docs/" + file.slice(0, -3) + "/index.html",
  ),
]) {
  assert(html.includes(page), "Missing " + page);
}
for (const path of html) {
  const page = readFileSync(join("build", path), "utf8");
  assert.match(page, /<html\b[^>]*\blang="en"/i, path);
  if (path === "index.html") assert.doesNotMatch(page, /\p{Script=Hangul}/u, path);
  assert.doesNotMatch(page, /<script\b/i, path);
  assert.match(page, /<h1\b/i, path);
  assert.doesNotMatch(page, /href="(?!https:)[^"]*\.md"/i, path);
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
