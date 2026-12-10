// expect: E139 not-callable @6:25
// `make` is a function, not a class.
const make = () => ({ size: 1 })

/** The made. */
export const made = new make()
