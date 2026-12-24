/** Silhouettes on a 16 px grid. Every path ends at the same burrow entrance. */
export const silhouettes = {
  Steps: "M1 15V9L5 5V9L9 5V9L15 3V15",
  Ears: "M1 15V11L4 8L2 2L4 0L7 3V7H9V3L12 0L14 2L12 8L15 11V15",
  Peak: "M0 15L8 1L16 15",
  Clover: "M3 15A4 4 0 1 1 4 7A4 4 0 1 1 12 7A4 4 0 1 1 13 15",
  Fort: "M1 15V2H4V5H6V2H10V5H12V2H15V15",
  Spruce: "M3 15L0 12L5 7H2L8 1L14 7H11L16 12L13 15",
  Mushroom: "M3 15V10H0V8A8 8 0 0 1 16 8V10H13V15",
  Kite: "M5 15L0 8L8 0L16 8L11 15",
  Wing: "M1 15V2L7 8H9L15 2V11L11 15",
  Crown: "M2 15L0 4L5 7L8 1L11 7L16 4L14 15",
  Plus: "M4 15V12H0V5H4V1H12V5H16V12H12V15",
  Moon: "M5 15A7.5 7.5 0 0 1 7 0A7 7 0 0 0 15 9L11 15",
};
export type Mark = keyof typeof silhouettes | number;
export const marks = Object.keys(silhouettes) as (keyof typeof silhouettes)[];

/** A rename or a change of router must never change an existing mark. */
export function nextMark(used: Mark[]): Mark {
  let number = marks.length + 1;
  while (used.includes(number)) number++;
  return marks.find((mark) => !used.includes(mark)) ?? number;
}
