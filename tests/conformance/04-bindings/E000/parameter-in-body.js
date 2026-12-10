// expect: E000 syntax @10:9
// The body of a function is where its parameters live.
/**
 * Scale.
 *
 * @param factor The factor.
 * @returns What it gives.
 */
export const scale = (factor) => {
  const factor = 2
  return factor
}
