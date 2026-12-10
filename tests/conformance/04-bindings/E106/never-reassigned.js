// expect: E106 unused-let @4:1 "let" -> "const"
// `count` is given a value once and never another.
/** The count. */
let count = 1

export { count }
