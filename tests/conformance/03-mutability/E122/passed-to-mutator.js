// expect: E122 write-to-frozen @14:9
// `raise` writes to what it is passed, and what it is passed here is frozen.
function raise(limits) {
  limits.high += 1
}

/**
 * Settle.
 *
 * @returns What it gives.
 */
export function settle() {
  const limits = Object.freeze({ low: 0, high: 5 })
  raise(limits)
  return limits.high
}
