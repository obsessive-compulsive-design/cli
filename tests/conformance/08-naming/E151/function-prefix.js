// expect: E151 boolean-name @3:17
// A function that gives a number is no `has`.
export function hasItems(list) {
  return list.length
}

export const SIZE = hasItems([1, 2])
