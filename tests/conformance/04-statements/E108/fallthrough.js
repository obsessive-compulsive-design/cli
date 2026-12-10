// expect: E108 fallthrough @12:5
// The block of `case 1` ends without leaving the `switch`: it runs on into `case 2`.
/**
 * Describe.
 *
 * @param level The level.
 * @returns What it gives.
 */
export function describe(level) {
  let text = "none"
  switch (level) {
    case 1: {
      text = "low"
    }
    case 2: {
      text = "high"
      break
    }
    default: {
      text = "unknown"
    }
  }
  return text
}
