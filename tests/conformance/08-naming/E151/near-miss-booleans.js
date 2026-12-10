// A boolean of each kind named as one, a name that only starts like the prefix, and
// what may be `undefined` as well, which is not covered: no diagnostic.
const IS_READY = true

const island = Object.freeze(["a"])

const maybe = [true, false].find((isOn) => isOn)

class Door {
  isOpen = false

  hasLock() {
    return this.isOpen === IS_READY
  }
}

/**
 * Is na n2.
 *
 * @param value The value.
 * @returns What it gives.
 */
export function isNaN2(value) {
  return Number.isNaN(value) || value === 2
}

/** The report. */
export const report = [island, maybe, new Door(), isNaN2(1)]
