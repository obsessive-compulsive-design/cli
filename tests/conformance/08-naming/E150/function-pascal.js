// expect: E150 naming-case @3:17
// A function is in camelCase.
export function ParseText(text) {
  return text.trim()
}

export const PARSED = ParseText(" a ")
