// expect: E133 removed-global-or-member @6:26
// `substr` is removed: `slice` and `substring` do what it did.
const NAME = "strict"

/** The tail. */
export const tail = NAME.substr(1)
