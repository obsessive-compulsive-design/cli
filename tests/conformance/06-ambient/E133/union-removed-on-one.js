// expect: E133 removed-global-or-member @9:27
// `substr` is removed from a string, whatever the other value this may be has.
const cut = Object.freeze({ substr: (from) => from })

const flag = Math.random() < 0.5

const value = flag ? "text" : cut

export const part = value.substr(1)
