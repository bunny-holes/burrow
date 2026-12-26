import { latestPreview } from "#lib/server/preview.js";
import type { PageServerLoad } from "./$types";

export const load: PageServerLoad = () => ({ preview: latestPreview() });
