import { getLocale, localizeHref } from "#lib/paraglide/runtime.js";
import { translations } from "#lib/translations.js";
import korean from "../../../../design/CONCEPT.ko.md?raw";
import { Marked } from "marked";
import concept from "../../../../design/CONCEPT.md?raw";
import draft from "../../../../design/src/routes/+page.svelte?raw";
import { pairs, ramps } from "./colours";
import type { PageServerLoad } from "./$types";

const sources = translations("CONCEPT.md", concept, korean);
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
  "장소",
  "다른 곳의 컴퓨터",
  "원격 데스크톱",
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
  "Places",
  "Elsewhere",
  "Remote Desktop",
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
    if (token.type === "link" && /^\.\.\/docs\/(ko\/)?settings\.md$/.test(token.href))
      token.href = localizeHref("/docs/settings/");
  },
});

function block(source: string, id: string, level: number) {
  const [heading, ...body] = source.trim().split("\n");
  const title = heading.slice(level + 1);
  if ((getLocale() === "en" && title !== id) || !body.join("").trim())
    throw new Error("Missing concept text for " + id);
  return { id, title, html: markdown.parse(body.join("\n"), { async: false }) };
}

export const load: PageServerLoad = () => {
  const [intro, ...parts] = sources[getLocale()].split(/(?=^## )/m);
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
      (getLocale() === "en" && heading.trim() !== "## Draft notes") ||
      items.length !== examples.length ||
      items.length !== names.length
    ) {
      throw new Error("Missing draft note translation");
    }
    return {
      id: sections[i],
      title: heading.trim().slice(3),
      notes: examples.map((title, index) => ({
        ...block(items[index], title, 3),
        number: String(index + 1).padStart(2, "0"),
      })),
    };
  });
  return { intro: block(intro, "The Burrow desk", 1), articles, ramps, pairs };
};
