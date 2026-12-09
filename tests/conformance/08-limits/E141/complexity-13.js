// expect: E141 cyclomatic-complexity @6:17
// Generated from the limits of sjs-lint, not written by hand:
// SJS_UPDATE_SNAPSHOTS=1 cargo test -p sjs-cli --test limits
const value = Math.random()

export function grade() {
  let total = 0
  if (value > 1) {
    total += 1
  }
  if (value > 2) {
    total += 1
  }
  if (value > 3) {
    total += 1
  }
  if (value > 4) {
    total += 1
  }
  if (value > 5) {
    total += 1
  }
  if (value > 6) {
    total += 1
  }
  if (value > 7) {
    total += 1
  }
  if (value > 8) {
    total += 1
  }
  if (value > 9) {
    total += 1
  }
  if (value > 10) {
    total += 1
  }
  if (value > 11) {
    total += 1
  }
  if (value > 12) {
    total += 1
  }
  return total
}
