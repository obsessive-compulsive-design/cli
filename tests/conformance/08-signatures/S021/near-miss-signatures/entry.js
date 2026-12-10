// A signature as wide as its calls, the widest of them in a test; one no call uses at
// all; one the calls alone give its type; and a generic one: no diagnostic.
import { format } from "./format.js"

/**
 * Writes a value in brackets.
 *
 * @param value The value.
 * @returns The text.
 */
export const show = (value) => format(value)

/**
 * Writes a value in brackets, for no one yet.
 *
 * @param value The value.
 * @returns The text.
 */
export const unused = (value) => format(value)

/**
 * Doubles a number.
 *
 * @param value The number.
 * @returns Twice the number.
 */
export const double = (value) => value * 2

/**
 * Gives back what it is given.
 *
 * @param value Anything.
 * @returns The same.
 */
export const same = (value) => value

/** Two and four, written, and a word. */
export const SHOWN = [show(double(1)), same("word")].join(" ")
