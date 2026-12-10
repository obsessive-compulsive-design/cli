// expect: S004 trailing-comma @6:7 "" -> ","
// An object with a line break after its `{` stays one key per line, so it ends in a comma.
/** The o. */
const o = {
  a: 1,
  b: 2
}

export { o }
