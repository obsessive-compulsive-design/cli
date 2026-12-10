/**
 * Writes a value as text.
 *
 * @param value The value.
 * @returns The text.
 */
export const format = (value) => `<${value}>`

/** A number and a word, written. */
export const SAMPLES = [format(1.5), format("word")].join(" ")
