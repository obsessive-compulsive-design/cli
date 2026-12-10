// expect: E150 naming-case @4:9
// A constant in a function is no constant of the module.
export function area(width) {
  const HEIGHT = 2
  return width * HEIGHT
}

export const AREA = area(3)
