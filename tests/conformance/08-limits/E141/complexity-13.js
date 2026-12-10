// expect: E141 cyclomatic-complexity @11:17
// Generated from the limits of sjs-lint, not written by hand:
// SJS_UPDATE_SNAPSHOTS=1 cargo test -p sjs-cli --test limits
const VALUE = Math.random()

/**
 * Counts.
 *
 * @returns The count.
 */
export function grade() {
  let total = 0
  if (VALUE > 1) {
    total += 1
  }
  if (VALUE > 2) {
    total += 1
  }
  if (VALUE > 3) {
    total += 1
  }
  if (VALUE > 4) {
    total += 1
  }
  if (VALUE > 5) {
    total += 1
  }
  if (VALUE > 6) {
    total += 1
  }
  if (VALUE > 7) {
    total += 1
  }
  if (VALUE > 8) {
    total += 1
  }
  if (VALUE > 9) {
    total += 1
  }
  if (VALUE > 10) {
    total += 1
  }
  if (VALUE > 11) {
    total += 1
  }
  if (VALUE > 12) {
    total += 1
  }
  return total
}
