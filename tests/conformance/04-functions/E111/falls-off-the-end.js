// expect: E111 mixed-return @11:5
// With `found` false the function returns nothing at all.
/**
 * Label.
 *
 * @param found The found.
 * @returns What it gives.
 */
export function label(found) {
  if (found) {
    return "found"
  }
}
