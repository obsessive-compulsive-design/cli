// expect: E150 naming-case @9:17
// A function is in camelCase.
/**
 * Parse text.
 *
 * @param text The text.
 * @returns What it gives.
 */
export function ParseText(text) {
  return text.trim()
}

/** The parsed. */
export const PARSED = ParseText(" a ")
