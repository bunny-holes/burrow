import assert from "node:assert/strict";
import { readFileSync } from "node:fs";

function catalog(locale) {
  return JSON.parse(readFileSync("messages/" + locale + ".json", "utf8"));
}

export const en = catalog("en");
export const ko = catalog("ko");
const keys = Object.keys(en);
assert(keys.length);
assert.deepEqual(new Set(keys), new Set(Object.keys(ko)), "Message keys differ");
const names = new Set([
  "brand",
  "siteName",
  "github",
  "licence",
  "mac",
  "windows",
  "linux",
  "releaseTime",
  "otherLanguage",
]);
for (const key of keys) {
  assert(en[key].trim() && ko[key].trim(), "Empty message " + key);
  if (!names.has(key)) assert.match(ko[key], /\p{Script=Hangul}/u, key);
  const inputs = (text) => new Set(text.match(/\{\w+\}/g));
  assert.deepEqual(inputs(en[key]), inputs(ko[key]), "Message inputs differ for " + key);
}
console.log(keys.length + " English and Korean message pairs checked.");
