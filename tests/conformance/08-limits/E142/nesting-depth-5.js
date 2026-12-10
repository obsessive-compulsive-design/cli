// expect: E142 nesting-depth @6:17
// Generated from the limits of sjs-lint, not written by hand:
// SJS_UPDATE_SNAPSHOTS=1 cargo test -p sjs-cli --test limits
const VALUE = Math.random()

export function sift() {
  let total = 0
  if (VALUE > 1) {
    if (VALUE > 2) {
      if (VALUE > 3) {
        if (VALUE > 4) {
          if (VALUE > 5) {
            total += 1
          }
        }
      }
    }
  }
  return total
}
