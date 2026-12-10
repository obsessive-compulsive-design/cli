// expect: E121 constant-condition @11:10
// `count` is a number, never `undefined` or `null`: the right of `??` is never used.
/**
 * Or zero.
 *
 * @param flag The flag.
 * @returns What it gives.
 */
export function orZero(flag) {
  const count = flag ? 1 : 2
  return count ?? 0
}
