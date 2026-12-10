// expect: E134 duplicate-key @4:19
// The later value wins, so the first is dead (SPEC.md §4.6).
/** The o. */
const o = { a: 1, a: 2 }

export { o }
