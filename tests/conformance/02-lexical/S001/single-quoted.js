// expect: S001 single-quoted-string @3:11 "'a'" -> "\"a\""
// A single-quoted string is a style finding whose replacement uses double quotes.
const A = 'a'

export { A as a }
