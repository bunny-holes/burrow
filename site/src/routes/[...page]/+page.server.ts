import { error } from "@sveltejs/kit";
import { Marked } from "marked";
import changelog from "../../../../CHANGELOG.md?raw";
import type { EntryGenerator, PageServerLoad } from "./$types";

const sources = import.meta.glob<string>("../../../../docs/*.md", {
  eager: true,
  import: "default",
  query: "?raw",
});

const pages = new Map([["changelog", changelog]]);
const links = new Map([
  ["../CHANGELOG.md", "/changelog/"],
  ["../design/CONCEPT.md", "/concept/"],
  ["https://burrow.xiyo.dev/download/", "/download/"],
]);
const notes = import.meta.glob(
  "../../../../{AGENTS,HANDOFF,design/PLAN,design/UI,design/ARCHITECTURE}.md",
  { query: "?raw" },
);
for (const path of Object.keys(notes)) {
  const file = path.slice("../../../../".length);
  links.set("../" + file, "https://github.com/bunny-holes/burrow/blob/next/" + file);
}
for (const [path, source] of Object.entries(sources)) {
  const file = path.slice(path.lastIndexOf("/") + 1);
  const page = file === "README.md" ? "docs" : "docs/" + file.slice(0, -3);
  pages.set(page, source);
  links.set(file, "/" + page + "/");
}

export const entries: EntryGenerator = () => [...pages.keys()].map((page) => ({ page }));

// The changelog uses angle brackets for placeholders like <name>. Keep them visible as text.
const markdown = new Marked({
  renderer: {
    html({ text }) {
      return text.replaceAll("&", "&amp;").replaceAll("<", "&lt;").replaceAll(">", "&gt;");
    },
  },
  walkTokens(token) {
    if (token.type !== "link" && token.type !== "image") return;
    if (token.href.startsWith("https://") && !links.has(token.href)) return;
    const href = links.get(token.href);
    if (!href) throw new Error("Unknown document link " + token.href);
    token.href = href;
  },
});

export const load: PageServerLoad = ({ params }) => {
  const source = pages.get(params.page.replace(/\/$/, ""));
  if (!source) error(404, "Page not found");
  const title = source.match(/^# (.+)$/m)?.[1];
  if (!title) throw new Error("Missing title in " + params.page);
  return { title, html: markdown.parse(source, { async: false }) };
};
