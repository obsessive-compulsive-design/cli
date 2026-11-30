// expect: E122 write-to-frozen @9:3
// expect: E122 write-to-frozen @11:9
// `limits` is written to, then frozen: from there on a write to it throws, and so does
// a method that changes the frozen list.
export function settle() {
  const limits = { low: 0, high: 5 }
  limits.low = 1
  Object.freeze(limits)
  limits.high = 9
  const steps = Object.freeze([1, 2])
  steps.push(3)
  return limits.low + steps.length
}
