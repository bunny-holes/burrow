import { latestPreview } from "#lib/server/preview.js";
import { m } from "#lib/paraglide/messages.js";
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
  required(plan.match(/주황 판은 "(지금 보고 있는 이 컴퓨터)"/)?.[1], "PLAN.md §0 orange card");
  for (const word of ["Keyboard", "Mouse", "One desk"])
    required(
      words.find((w) => w === word),
      "draft " + word,
    );
  required(ui.match(/^## (Porting the draft)$/m)?.[1], "UI.md Porting the draft");
  return {
    version,
    preview: latestPreview(),
    name: required(cover.match(/>(BURROW)<\/span>/)?.[1], "draft wordmark"),
    tagline: [m.keyboard(), m.mouse(), m.oneDesk()],
    uiTitle: m.porting(),
  };
};
