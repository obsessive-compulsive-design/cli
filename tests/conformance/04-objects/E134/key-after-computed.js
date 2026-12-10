// expect: E134 duplicate-key @6:32
// A key spelled outright repeats a computed one just the same.
const KEY = "size"

/** The box. */
export const box = { [KEY]: 1, size: 2 }
