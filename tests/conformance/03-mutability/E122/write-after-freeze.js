// expect: E122 write-to-frozen @14:3
// expect: E122 write-to-frozen @16:9
// `limits` is written to, then frozen: from there on a write to it throws, and so does
// a method that changes the frozen list.
/**
 * Settle.
 *
 * @returns What it gives.
 */
export function settle() {
  const limits = { low: 0, high: 5 }
  limits.low = 1
  Object.freeze(limits)
  limits.high = 9
  const steps = Object.freeze([1, 2])
  steps.push(3)
  return limits.low + steps.length
}
