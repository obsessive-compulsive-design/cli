// expect: E133 removed-global-or-member @5:25
// A removed method is removed whether or not it is called.
const text = "text"

export const cut = text.substr
