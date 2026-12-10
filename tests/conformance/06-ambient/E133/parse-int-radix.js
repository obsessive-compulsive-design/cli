// expect: E133 removed-global-or-member @4:22
// Without a radix `Number.parseInt` guesses one from the text.
/** The count. */
export const COUNT = Number.parseInt("08")
