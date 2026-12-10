// expect: E133 removed-global-or-member @4:23
// A pattern built from text is checked by nothing: write a regex literal.
/** The digits. */
export const digits = new RegExp("\\d+")
