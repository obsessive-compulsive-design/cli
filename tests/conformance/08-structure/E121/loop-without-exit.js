// expect: E121 constant-condition @10:10
// The body of `while (true)` has no `break`, `return` or `throw`: the loop never ends.
/**
 * Spin.
 *
 * @param tick The tick.
 * @returns Nothing: it never ends.
 */
export function spin(tick) {
  while (true) {
    tick()
  }
}
