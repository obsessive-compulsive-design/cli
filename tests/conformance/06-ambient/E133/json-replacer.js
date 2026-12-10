// expect: E133 removed-global-or-member @6:44
// A replacer rewrites the value as it is written: shape it first.
const config = Object.freeze({ name: "strict", secret: "x" })

/** The text. */
export const TEXT = JSON.stringify(config, ["name"])
