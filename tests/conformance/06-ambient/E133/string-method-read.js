// expect: E133 removed-global-or-member @6:25
// A removed method is removed whether or not it is called.
const TEXT = "text"

/** The cut. */
export const cut = TEXT.substr
