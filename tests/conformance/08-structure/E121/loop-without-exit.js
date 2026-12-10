// expect: E121 constant-condition @9:10
// The body of `while (true)` has no `break`, `return` or `throw`: the loop never ends.
/**
 * Spin.
 *
 * @param tick The tick.
 */
export function spin(tick) {
  while (true) {
    tick()
  }
}
