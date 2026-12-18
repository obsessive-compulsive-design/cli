// `limits` is written to and then frozen, and only read from there on: no diagnostic.
/**
 * Settle.
 *
 * @returns What it gives.
 */
export function settle() {
  const limits = { low: 0, high: 5 }
  limits.low = 1
  Object.freeze(limits)
  return limits.low + limits.high
}
