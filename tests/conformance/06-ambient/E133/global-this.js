// expect: E133 removed-global-or-member @4:22
// `globalThis` is removed, whatever is read from it.
/** The value. */
export const value = globalThis.value
