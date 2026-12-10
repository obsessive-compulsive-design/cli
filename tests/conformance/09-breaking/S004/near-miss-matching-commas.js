// expect: S006 line-too-long @2:1
// expect: S006 line-too-long @16:12 "_aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa, ..._est" -> "\n  _aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa,\n  ..._est\n"
// A single-line list without a comma, a kept multi-line object with one, and a
// parameter list ending in a _est parameter, which the layout breaks without a comma
// after the _est: no S004.
/** The a. */
const a = [1, 2]

/** The o. */
const o = {
  a: 1,
  b: 2,
}

/** F. */
function f(_aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa, ..._est) {}

f(1)

export { a, o }
