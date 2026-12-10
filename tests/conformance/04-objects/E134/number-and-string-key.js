// expect: E134 duplicate-key @4:21
// `1` and `"1"` spell the same key, as ES compares them.
/** The o. */
const o = { 1: "a", "1": "b" }

export { o }
