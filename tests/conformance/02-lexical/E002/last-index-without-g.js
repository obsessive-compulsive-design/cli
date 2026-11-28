// expect: E002 regex-flags @6:25
// Only a regex with `g` or `y` moves its `lastIndex`: read of this one, it is always
// where it started.
const vowel = /[aeiou]/v

export const at = vowel.lastIndex
