import cargo from "../../../Cargo.toml?raw";
import draft from "../../../design/src/routes/+page.svelte?raw";
import plan from "../../../design/PLAN.md?raw";
import ui from "../../../design/UI.md?raw";
import type { PageServerLoad } from "./$types";

function required(value: string | undefined, name: string) {
  if (!value) throw new Error("Missing " + name);
  return value;
}

export const load: PageServerLoad = () => {
  const version = required(
    cargo.match(/^\[workspace\.package\]\s+version\s*=\s*"([^"]+)"/m)?.[1],
    "Cargo.toml workspace.package.version",
  );
  const cover = required(draft.match(/<header\b[^>]*>([\s\S]*?)<\/header>/)?.[1], "draft header");
  const words = [...cover.matchAll(/<span>([^<]+)<\/span>/g)].map((match) => match[1]);
  const notes = required(draft.match(/const notes = \[([\s\S]*?)\];/)?.[1], "draft notes");
  const byTitle = new Map(
    [...notes.matchAll(/\['([^']+)', '([^']+)'\]/g)].map(([, key, text]) => [key, text]),
  );
  return {
    version,
    name: required(cover.match(/>(BURROW)<\/span>/)?.[1], "draft wordmark"),
    tagline: ["Keyboard", "Mouse", "One desk"].map((word) =>
      required(
        words.find((w) => w === word),
        "draft " + word,
      ),
    ),
    concept: required(plan.match(/주황 판은 "([^"]+)"/)?.[1], "PLAN.md §0 orange card"),
    notes: ["선", "기호", "움직이지 않는 화면"].map((title) => ({
      title,
      body: required(byTitle.get(title), "draft note " + title),
    })),
    uiTitle: required(ui.match(/^## (Porting the draft)$/m)?.[1], "UI.md Porting the draft"),
  };
};
