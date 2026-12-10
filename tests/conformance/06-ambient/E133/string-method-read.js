// expect: E133 removed-global-or-member @5:25
// A removed method is removed whether or not it is called.
const TEXT = "text"

export const cut = TEXT.substr
