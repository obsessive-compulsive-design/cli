// expect: E135 use-before-declaration @4:22
// `limit` is declared on the next line: here it holds nothing yet.
/** The first. */
export const FIRST = LIMIT

const LIMIT = 1

/** The second. */
export const SECOND = LIMIT
