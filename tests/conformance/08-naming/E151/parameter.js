// expect: E151 boolean-name @3:24
// A parameter that is a boolean reads as one.
export const toggle = (on = false) => on ? 0 : 1

export const ONE = toggle()
