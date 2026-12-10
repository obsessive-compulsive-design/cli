// expect: E133 removed-global-or-member @6:30
// Without a comparator `toSorted` orders by text: 10 comes before 9.
const sizes = Object.freeze([10, 9, 1])

/** The ordered. */
export const ordered = sizes.toSorted()
