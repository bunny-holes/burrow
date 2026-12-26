import { m } from "#lib/paraglide/messages.js";
import source from "../../../../target/releases.json?raw";

type Asset = { name: string; size: number; url: string; state: string };
type Release = {
  tagName: string;
  publishedAt: string;
  isDraft: boolean;
  isPrerelease: boolean;
  assets: Asset[];
};

function previewFiles(release: Release) {
  const { tagName, publishedAt, assets } = release;
  if (
    !/^v2\.0\.0-next\.\d+$/.test(tagName) ||
    release.isDraft !== false ||
    release.isPrerelease !== true ||
    !assets.length ||
    !Number.isFinite(Date.parse(publishedAt))
  ) {
    throw new Error("Invalid release " + tagName);
  }
  // Only link files produced by preview.yml and returned by GitHub.
  const known = new Map([
    ["burrow-" + tagName.slice(1) + "-macos-arm64.zip", { label: m.mac(), open: m.previewOpen() }],
    ["sums.txt", { label: m.checksums(), open: m.sumOpen() }],
  ]);
  const files = assets.map(({ name, url, size, state }) => {
    const entry = known.get(name);
    if (!entry) throw new Error("Unknown release asset " + name);
    if (
      state !== "uploaded" ||
      !Number.isSafeInteger(size) ||
      size <= 0 ||
      url !== "https://github.com/bunny-holes/burrow/releases/download/" + tagName + "/" + name
    ) {
      throw new Error("Invalid release asset " + name);
    }
    known.delete(name);
    return { ...entry, name, url, bytes: size.toLocaleString("en-US") };
  });
  if (known.size) throw new Error("Missing release assets " + [...known.keys()].join(", "));
  const mac = files.find((file) => file.name.endsWith("-macos-arm64.zip"));
  if (!mac) throw new Error("Missing Apple silicon ZIP");
  return { tagName, date: publishedAt.slice(0, 10), files, mac };
}

export function latestPreview() {
  const { preview }: { preview: Release | null } = JSON.parse(source);
  return preview === null ? null : previewFiles(preview);
}
