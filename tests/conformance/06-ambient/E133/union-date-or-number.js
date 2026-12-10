// expect: E133 removed-global-or-member @8:26
// A `Date` or a number: the local getter is removed from the `Date`, and that is said.
const IS_FLAG = Math.random() < 0.5

const when = IS_FLAG ? new Date(0) : 1

/** The year. */
export const year = when.getFullYear()
