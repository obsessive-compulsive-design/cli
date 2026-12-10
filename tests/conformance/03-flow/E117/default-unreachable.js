// expect: E117 unreachable-code @18:5
// Every value of `level` is named by a `case`: nothing is left for the `default`.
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
      return 1
    }
    case "high": {
      return 2
    }
    default: {
      return 0
    }
  }
}
