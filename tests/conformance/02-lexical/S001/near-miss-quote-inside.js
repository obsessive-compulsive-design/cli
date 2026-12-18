// A single quote inside a double-quoted string or a template is text: no diagnostic.
/** The a. */
const A = "it's"

/** The b. */
const B = `'b'`

export { A as a, B as b }
