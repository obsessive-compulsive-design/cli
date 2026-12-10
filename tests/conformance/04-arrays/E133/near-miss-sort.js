// A comparator for numbers, and none for an array of strings: no diagnostic.
const sizes = Object.freeze([10, 9, 1])

const names = Object.freeze(["b", "a"])

/** The ordered. */
export const ordered = [sizes.toSorted((a, b) => a - b), names.toSorted()]
