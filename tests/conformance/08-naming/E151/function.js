// expect: E151 boolean-name @3:17
// A function that gives a boolean is named as one.
export function small(size) {
  return size < 10
}

export const IS_SMALL = small(2)
