// expect: E133 removed-global-or-member @10:27
// `substr` is removed from a string, whatever the other value this may be has.
const cut = Object.freeze({ substr: (from) => from })

const IS_FLAG = Math.random() < 0.5

const value = IS_FLAG ? "text" : cut

/** The part. */
export const part = value.substr(1)
