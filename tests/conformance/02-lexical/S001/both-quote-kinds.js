// expect: S001 single-quoted-string @4:11 "'say \"hi\"'" -> "\"say \\\"hi\\\"\""
// expect: S001 single-quoted-string @5:11 "'it\\'s'" -> "\"it's\""
// Only what the quotes force changes: a bare " gains a backslash, an escaped ' loses one.
const S = 'say "hi"'
const T = 'it\'s'

export { S as s, T as t }
