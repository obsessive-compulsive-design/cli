// expect: E125 template-non-string @17:25
// `last` is `undefined` until `note` runs, so it is `string | undefined`.
let last = undefined

/**
 * Note.
 *
 * @param text The text.
 * @returns What it gives.
 */
export const note = (text) => {
  last = "seen"
  return text
}

/** The shown. */
export const SHOWN = `${last}`
