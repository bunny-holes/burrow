import { Marked } from "marked";
import concept from "../../../../design/CONCEPT.md?raw";
import draft from "../../../../design/src/routes/+page.svelte?raw";
import { pairs, ramps } from "./colours";
import type { PageServerLoad } from "./$types";

const originals = [
  "선",
  "모서리",
  "움직이지 않는 화면",
  "서버도 클라이언트도 없음",
  "기호",
  "암호화",
  "설정",
  "한눈에 볼 것",
  "포트",
  "판",
  "찾은 컴퓨터",
  "짝 맺기",
  "알림",
  "꾹 누르기와 물어보기",
];
const examples = [
  "Lines",
  "Corners",
  "A steady layout",
  "Equal peers",
  "Symbols",
  "Encryption",
  "Settings",
  "At a glance",
  "Ports",
  "Plates",
  "Found nearby",
  "Pairing",
  "Notices",
  "Hold and confirm",
] as const;
const sections = [
  "Principles",
  "Draft notes",
  "State grammar",
  "Colour",
  "Type",
  "Logo",
  "What to leave out",
];

const markdown = new Marked({
  walkTokens(token) {
    if (token.type === "link" && token.href === "../docs/settings.md")
      token.href = "/docs/settings/";
  },
});

function block(source: string, expected: string, level: number) {
  const [heading, ...body] = source.trim().split("\n");
  if (heading !== "#".repeat(level) + " " + expected || !body.join("").trim()) {
    throw new Error("Missing concept text for " + expected);
  }
  return { title: expected, html: markdown.parse(body.join("\n"), { async: false }) };
}

export const load: PageServerLoad = () => {
  const [intro, ...parts] = concept.split(/(?=^## )/m);
  const notes = draft.match(/const notes = \[([\s\S]*?)\];/)?.[1] ?? "";
  const names = [...notes.matchAll(/^\s*\['([^']+)', '(.+)'\],/gm)].map((match) => match[1]);
  if (
    parts.length !== sections.length ||
    names.length !== originals.length ||
    names.some((name, i) => name !== originals[i])
  ) {
    throw new Error("Update the English concept and examples for every draft note");
  }
  const articles = parts.map((part, i) => {
    if (sections[i] !== "Draft notes") return block(part, sections[i], 2);
    const [heading, ...items] = part.split(/(?=^### )/m);
    if (
      heading.trim() !== "## Draft notes" ||
      items.length !== examples.length ||
      items.length !== names.length
    ) {
      throw new Error("Missing draft note translation");
    }
    return {
      title: sections[i],
      notes: examples.map((title, index) => ({
        ...block(items[index], title, 3),
        title,
        number: String(index + 1).padStart(2, "0"),
      })),
    };
  });
  return { intro: block(intro, "The Burrow desk", 1), articles, ramps, pairs };
};
