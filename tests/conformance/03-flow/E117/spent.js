// expect: E117 unreachable-code @20:10
// The `switch` names every value of `level` and each `case` leaves: past it nothing
// is left of `level`, and a use of it is never reached.
/**
 * Weight.
 *
 * @param flag The flag.
 * @returns What it gives.
 */
export function weight(flag) {
  const level = flag ? "low" : "high"
  switch (level) {
    case "low": {
      return "1"
    }
    case "high": {
      return "2"
    }
  }
  return level
}
