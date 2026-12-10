// A regex with `g` goes to `matchAll`, `replaceAll` and `split`, and its `lastIndex`
// is read; one without is tested and replaced once; a match is told from `null` before
// its groups are read: no diagnostic.
const every = /(?<vowel>[aeiou])/gv

const first = /[aeiou]/v

/**
 * Vowels.
 *
 * @param text The text.
 * @returns What it gives.
 */
export function vowels(text) {
  return [...text.matchAll(every)].length + text.split(every).length
}

/**
 * Hide.
 *
 * @param text The text.
 * @returns What it gives.
 */
export function hide(text) {
  return first.test(text) ? text.replaceAll(every, "*") : text.replace(first, "*")
}

/**
 * First vowel.
 *
 * @param text The text.
 * @returns What it gives.
 */
export function firstVowel(text) {
  const found = every.exec(text)
  if (found === null) {
    return ""
  }
  return found.groups.vowel ?? found[0]
}

/** The where. */
export const WHERE = every.lastIndex
