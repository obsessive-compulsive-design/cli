// The kept members of strings, numbers, `Math`, `BigInt` and `JSON`: no diagnostic.
const NAME = "strict"

const RATIO = Math.max(1, 2) / Math.PI

/** The text. */
export const text = [
  NAME.slice(1).toUpperCase(),
  RATIO.toFixed(2),
  BigInt.asIntN(8, 10n).toString(2),
  JSON.stringify({ name: NAME }, undefined, 2),
]

/** The count. */
export const COUNT = Number.parseInt("08", 10) + (NAME.codePointAt(0) ?? 0)

/** The copy. */
export const copy = structuredClone({ name: NAME, parts: NAME.split("") })
