import { m } from "#lib/paraglide/messages.js";
import source from "../../../../target/releases.json?raw";
import type { PageServerLoad } from "./$types";

type Asset = { name: string; size: number; url: string; state: string };
type Release = {
  tagName: string;
  publishedAt: string;
  isDraft: boolean;
  isPrerelease: boolean;
  assets: Asset[];
};

const platforms = ["macOS", "Windows", "Ubuntu"] as const;
type Package = { platform: (typeof platforms)[number] | "Checksums"; open: string };

function files(version: string, preview: boolean) {
  // The 1.x packages are frozen at their release names. preview.yml produces the 2.0 ZIP.
  const prefix = "burrow-" + version + "-";
  const known = new Map<string, Package>();
  known.set("sums.txt", {
    platform: "Checksums",
    open: m.sumOpen(),
  });
  if (preview) {
    known.set(prefix + "macos-arm64.zip", {
      platform: "macOS",
      open: m.previewOpen(),
    });
  } else {
    for (const [arch, cpu] of [
      ["arm64", "Apple silicon"],
      ["x86_64", "Intel"],
    ]) {
      known.set(prefix + "macos-" + arch + ".dmg", {
        platform: "macOS",
        open: m.macDmg({ cpu }),
      });
    }
    known.set(prefix + "win-x64.msi", {
      platform: "Windows",
      open: m.msiOpen(),
    });
    known.set(prefix + "win-x64-portable.zip", {
      platform: "Windows",
      open: m.zipOpen(),
    });
    known.set("burrow-install.ps1", {
      platform: "Windows",
      open: m.scriptOpen(),
    });
    known.set(prefix + "ubuntu-resolute-x86_64.deb", {
      platform: "Ubuntu",
      open: m.debOpen(),
    });
  }
  return known;
}

function channel(release: Release, preview: boolean) {
  const { tagName, publishedAt, assets } = release;
  const tag = preview ? /^v2\.0\.0-next\.\d+$/ : /^v1\.\d+\.\d+$/;
  if (
    !tag.test(tagName) ||
    release.isDraft !== false ||
    release.isPrerelease !== preview ||
    !assets.length ||
    !Number.isFinite(Date.parse(publishedAt))
  ) {
    throw new Error("Invalid release " + tagName);
  }
  const known = files(tagName.slice(1), preview);
  const packages = assets.map(({ name, url, size, state }) => {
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
    return { ...entry, name, url, bytes: size.toLocaleString("en-US") };
  });
  const groups = [...platforms, "Checksums"]
    .map((platform) => ({
      platform,
      items: packages.filter((file) => file.platform === platform),
    }))
    .filter((group) => group.platform !== "Checksums" || group.items.length);
  return {
    tagName,
    date: publishedAt.slice(0, 10),
    groups,
    sums: packages.some((file) => file.name === "sums.txt"),
  };
}

export const load: PageServerLoad = () => {
  const { stable, preview }: { stable: Release; preview: Release | null } = JSON.parse(source);
  return {
    stable: channel(stable, false),
    preview: preview === null ? null : channel(preview, true),
  };
};
