// expect: S021 narrowable-signature @12:22
// `show` takes what `format` takes, a number or a string, and is only ever passed a
// number: its signature is wider than any call uses.
import { format } from "./format.js"

/**
 * Writes a value in brackets.
 *
 * @param value The value.
 * @returns The text.
 */
export const show = (value) => format(value)

/** Two, written. */
export const TWO = show(2)
