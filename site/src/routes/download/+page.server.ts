import { latestRelease } from "#lib/server/release.js";
import type { PageServerLoad } from "./$types";

export const load: PageServerLoad = () => ({ release: latestRelease() });
