// expect: E134 duplicate-key @5:32
// A key spelled outright repeats a computed one just the same.
const KEY = "size"

export const box = { [KEY]: 1, size: 2 }
