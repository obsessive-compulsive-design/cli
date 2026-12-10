// expect: S001 single-quoted-string @5:11 "'say \"hi\"'" -> "\"say \\\"hi\\\"\""
// expect: S001 single-quoted-string @7:11 "'it\\'s'" -> "\"it's\""
// Only what the quotes force changes: a bare " gains a backslash, an escaped ' loses one.
/** The s. */
const S = 'say "hi"'
/** The t. */
const T = 'it\'s'

export { S as s, T as t }
