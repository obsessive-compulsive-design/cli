// expect: S005 redundant-parentheses @7:3 "(a)" -> "a"
/** The a. */
let a = 0

/** Set. */
function set() {
  (a) = 1
}

export { a, set }
