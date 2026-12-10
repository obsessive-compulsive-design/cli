// Each binding is read, exported, or named as one nothing reads.
import { size } from "./size.js"

class Shape {}

function area() {
  return size
}

/**
 * Is shape.
 *
 * @param value The value.
 * @param _options The options.
 * @returns What it gives.
 */
export const isShape = (value, _options) => value instanceof Shape

/** The measure. */
export const measure = [area]

/**
 * Attempt.
 *
 * @param run The run.
 * @returns What it gives.
 */
export const attempt = (run) => {
  try {
    return run()
  } catch {
    return 0
  }
}

const _SPARE = 1

const { _dropped, ...others } = measure

export { others }
