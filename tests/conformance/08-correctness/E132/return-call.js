// expect: E132 commented-out-code @4:3
// A statement that was commented out, not removed.
export function double(value) {
  // return twice(value)
  return value * 2
}
