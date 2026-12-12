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
  // Keep the English notes tied to their named originals in the Korean draft.
  function note(original: string, title: string, body: string) {
    required(byTitle.get(original), "draft note " + original);
    return { title, body };
  }
  required(plan.match(/주황 판은 "(지금 보고 있는 이 컴퓨터)"/)?.[1], "PLAN.md §0 orange card");
  return {
    version,
    name: required(cover.match(/>(BURROW)<\/span>/)?.[1], "draft wordmark"),
    tagline: ["Keyboard", "Mouse", "One desk"].map((word) =>
      required(
        words.find((w) => w === word),
        "draft " + word,
      ),
    ),
    notes: [
      note(
        "선",
        "Lines",
        "A single solid 1 px line marks each boundary. Only broken connections use dashed lines. The only thick line is the ring around this computer.",
      ),
      note(
        "기호",
        "Symbols",
        "You read words and recognise symbols. Each symbol has one meaning throughout Burrow. Hover over it or focus it with the keyboard to see its name. Screen readers announce the same name.",
      ),
      note(
        "움직이지 않는 화면",
        "A steady layout",
        "Each state occupies the same space. Only the visible content changes, so button labels, status messages, notice banners and tab panels can change without moving anything around them.",
      ),
    ],
    uiTitle: required(ui.match(/^## (Porting the draft)$/m)?.[1], "UI.md Porting the draft"),
  };
};
