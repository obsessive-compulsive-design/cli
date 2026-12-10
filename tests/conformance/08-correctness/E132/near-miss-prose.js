// Prose is never code: a statement with none of `(`, `{`, `[`, `=`; words before a
// call; a URL; a note that begins with a label; words in parentheses; and a doc
// comment, whose example is documentation: no diagnostic.

// return value
// see double() below
// https://example.com/a?b=1
// TODO(#12): fix limit = 1
// (see above)

/**
 * Doubles a value.
 *
 * @param value the number
 * @returns twice the number
 * @example double(2)
 */
export function double(value) {
  // the caller checks that value >= 0
  return value * 2  // twice (2x)
}
