// Each is filled where its binding is in scope, from a nested arrow too: no diagnostic.
/** The names. */
export const names = []

/** The ages. */
export const ages = new Map()

/** The seen. */
export const seen = new Set()

const slots = []

/**
 * Record.
 *
 * @param name The name.
 * @param age The age.
 * @returns What it gives.
 */
export const record = (name, age) => {
  names.push(name)
  ages.set(name, age)
  seen.add(age)
  slots[0] = name
  return slots
}
