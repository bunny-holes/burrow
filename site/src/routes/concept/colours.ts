import scheme from "saseon/themes/saseon.css?raw";
import line from "saseon/line.css?raw";
import accents from "../../../../design/src/accents.css?raw";

function declarations(css: string) {
  return new Map(
    [...css.matchAll(/^\s*--([\w-]+):\s*([^;]+);/gm)].map(([, key, value]) => [key, value]),
  );
}

const palette = declarations(scheme);
const tokens = declarations(line + "\n" + accents);
const roles = ["primary", "secondary", "tertiary", "success", "warning", "error", "surface"];
const shades = ["50", "100", "200", "300", "400", "500", "600", "700", "800", "900", "950"];

function colour(key: string) {
  if (!palette.has("color-" + key)) throw new Error("Missing saseon colour " + key);
  return key;
}

export const ramps = roles.map((role) => ({
  role,
  cells: shades.map((shade) => ({
    shade,
    background: colour(role + "-" + shade),
    foreground: colour(role + "-contrast-" + shade),
  })),
}));

// Skeleton's paired variable (surface-950-50) names its light and dark shades in order.
export const pairs = [
  "ground",
  "panel",
  "panel2",
  "ink",
  "muted",
  "hair",
  "faint",
  "plate",
  "onplate",
  "accent",
  "onaccent",
  "accent-on-panel2",
  "accent-text",
].map((name) => {
  const value = tokens.get(name);
  if (!value) throw new Error("Missing line token " + name);
  const [first, second] = [...value.matchAll(/var\(--color-([\w-]+)\)/g)].map((m) => m[1]);
  const mirrored = first.match(/^(\w+)-(\d+)-(\d+)$/);
  const keys = mirrored
    ? [mirrored[1] + "-" + mirrored[2], mirrored[1] + "-" + mirrored[3]]
    : [first, second ?? first];
  return { name, keys: keys.map(colour) };
});
