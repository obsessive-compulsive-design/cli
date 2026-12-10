// expect: E134 duplicate-key @6:32
// `key` is the literal "size": the same key as the one spelled outright.
const KEY = "size"

/** The box. */
export const box = { size: 1, [KEY]: 2 }
