// A computed key that is another key, and one after a spread: no diagnostic.
const KEY = "size"

const base = Object.freeze({ size: 0 })

export const box = { width: 1, [KEY]: 2 }

export const copy = { size: 1, ...base, [KEY]: 3 }
