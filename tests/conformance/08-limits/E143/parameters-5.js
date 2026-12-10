// expect: E143 parameter-count @14:14
// Generated from the limits of sjs-lint, not written by hand:
// SJS_UPDATE_SNAPSHOTS=1 cargo test -p sjs-cli --test limits
/**
 * Adds its parts.
 *
 * @param part1 A part.
 * @param part2 A part.
 * @param part3 A part.
 * @param part4 A part.
 * @param part5 A part.
 * @returns The sum.
 */
export const sum = (part1, part2, part3, part4, part5) => part1 + part2 + part3 + part4 + part5

/** The sum of some. */
export const TOTAL = sum(1, 2, 3, 4, 5)
