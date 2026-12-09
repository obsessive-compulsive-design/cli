// expect: E142 nesting-depth @6:17
// Generated from the limits of sjs-lint, not written by hand:
// SJS_UPDATE_SNAPSHOTS=1 cargo test -p sjs-cli --test limits
const value = Math.random()

export function sift() {
  let total = 0
  if (value > 1) {
    if (value > 2) {
      if (value > 3) {
        if (value > 4) {
          if (value > 5) {
            total += 1
          }
        }
      }
    }
  }
  return total
}
