// A promise awaited, returned, stored and awaited later, or passed to `Promise.all`
// is used: no diagnostic.
const load = async () => await Promise.resolve(1)

/** The stored. */
export const stored = load()

/**
 * Later.
 *
 * @returns What it gives.
 */
export const later = async () => await stored

/**
 * Passed on.
 *
 * @returns What it gives.
 */
export const passedOn = () => load()

/** The both. */
export const both = await Promise.all([load(), load()])
