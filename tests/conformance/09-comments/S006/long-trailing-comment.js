// expect: S006 line-too-long @4:13
// A comment at the end of a line that it makes too long.
/** The x. */
const X = 1 // xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx

export { X as x }
