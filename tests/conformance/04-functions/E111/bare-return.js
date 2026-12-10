// expect: E111 mixed-return @11:5
// One path returns a value and another returns none.
/**
 * Label.
 *
 * @param found The found.
 * @returns What it gives.
 */
export function label(found) {
  if (found) {
    return
  }
  return "missing"
}
