// expect: E402 doc-mismatch @7:4
// A function that gives nothing has no `@returns`.
/**
 * Writes a number.
 *
 * @param value The number.
 * @returns Nothing at all.
 */
export function show(value) {
  console.log(value)
}
