// expect: S001 single-quoted-string @4:11 "'a'" -> "\"a\""
// A single-quoted string is a style finding whose replacement uses double quotes.
/** The a. */
const A = 'a'

export { A as a }
