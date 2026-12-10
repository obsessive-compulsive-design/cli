// expect: E133 removed-global-or-member @5:26
// `substr` is removed: `slice` and `substring` do what it did.
const NAME = "strict"

export const tail = NAME.substr(1)
