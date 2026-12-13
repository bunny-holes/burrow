// The comment on a translated heading identifies its English counterpart even when
// adjacent sections have the same depth. Strip the identifiers before Markdown rendering.
export function translations(file: string, en: string, translation: string) {
  if (!translation) throw new Error("Missing Korean translation of " + file);
  const headings = en.match(/^#{1,6} .+$/gm) ?? [];
  let index = 0;
  const ko = translation.replace(/^(#{1,6}) (.+)$/gm, (_, depth: string, title: string) => {
    const [label, original] = title.split(" <!-- ");
    if (!label.trim() || depth + " " + original !== headings[index++] + " -->") {
      throw new Error("Mismatched heading in " + file + ": " + title);
    }
    return depth + " " + label;
  });
  if (!headings.length || index !== headings.length || !/\p{Script=Hangul}/u.test(ko)) {
    throw new Error("Incomplete Korean translation of " + file);
  }
  return { en, ko };
}
