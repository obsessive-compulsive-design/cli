// expect: E133 removed-global-or-member @4:21
// A symbol of the program's own is removed; the protocol keys are kept.
/** The mine. */
export const mine = Symbol()

/** The key. */
export const key = Symbol.iterator
