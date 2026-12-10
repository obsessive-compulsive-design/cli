// expect: E133 removed-global-or-member @4:20
// `new Date()` reads the clock unseen: `Date.now()` says so.
/** The now. */
export const now = new Date()
