/**
 * Deep equality for `toEqual` and `toStrictEqual` (SPEC.md §10.2), written against `unknown`: every
 * value is told apart before it is read.
 */

const isObject = (value) => typeof value === "object" && value !== null

const verdictOf = (isSame) => isSame ? "same" : "different"

function arrays(left, right, state) {
  if (!Array.isArray(left) && !Array.isArray(right)) {
    return "other"
  }
  if (!Array.isArray(left) || !Array.isArray(right)) {
    return "different"
  }
  return verdictOf(
    left.length === right.length && left.every((item, at) => isSame(item, right[at], state)),
  )
}

function dates(left, right) {
  if (!(left instanceof Date) && !(right instanceof Date)) {
    return "other"
  }
  if (!(left instanceof Date) || !(right instanceof Date)) {
    return "different"
  }
  const [from, to] = [left.getTime(), right.getTime()]
  return verdictOf(from === to || Number.isNaN(from) && Number.isNaN(to))
}

function patterns(left, right) {
  if (!(left instanceof RegExp) && !(right instanceof RegExp)) {
    return "other"
  }
  if (!(left instanceof RegExp) || !(right instanceof RegExp)) {
    return "different"
  }
  return verdictOf(left.source === right.source && left.flags === right.flags)
}

function errors(left, right) {
  if (!(left instanceof Error) && !(right instanceof Error)) {
    return "other"
  }
  if (!(left instanceof Error) || !(right instanceof Error)) {
    return "different"
  }
  return verdictOf(left.name === right.name && left.message === right.message)
}

function sets(left, right, state) {
  if (!(left instanceof Set) && !(right instanceof Set)) {
    return "other"
  }
  if (!(left instanceof Set) || !(right instanceof Set)) {
    return "different"
  }
  const others = Object.freeze([...right])
  return verdictOf(
    left.size === right.size &&
      [...left].every((item) => others.some((other) => isSame(item, other, state))),
  )
}

function maps(left, right, state) {
  if (!(left instanceof Map) && !(right instanceof Map)) {
    return "other"
  }
  if (!(left instanceof Map) || !(right instanceof Map)) {
    return "different"
  }
  const others = Object.freeze([...right])
  const isHeld = ([key, value]) => others
    .some(([otherKey, other]) => isSame(key, otherKey, state) && isSame(value, other, state))
  return verdictOf(left.size === right.size && [...left].every(isHeld))
}

function views(left, right, state) {
  if (!ArrayBuffer.isView(left) && !ArrayBuffer.isView(right)) {
    return "other"
  }
  if (state.prototypeOf(left) !== state.prototypeOf(right)) {
    return "different"
  }
  if (left instanceof DataView && right instanceof DataView) {
    return verdictOf(isSame(new Uint8Array(left.buffer), new Uint8Array(right.buffer), state))
  }
  return verdictOf(isSame(Array.from(left), Array.from(right), state))
}

const keysOf = (value, isStrict) => Object
  .keys(value)
  .filter((key) => isStrict || value[key] !== undefined)

function shapes(left, right, state) {
  const keys = keysOf(left, state.isStrict)
  return verdictOf(
    keys.length === keysOf(right, state.isStrict).length &&
      keys.every((key) => Object.hasOwn(right, key) && isSame(left[key], right[key], state)),
  )
}

const KINDS = Object.freeze([arrays, dates, patterns, errors, sets, maps, views, shapes])

function isSameObject(left, right, state) {
  if (state.isStrict && state.prototypeOf(left) !== state.prototypeOf(right)) {
    return false
  }
  for (const compare of KINDS) {
    const verdict = compare(left, right, state)
    if (verdict !== "other") {
      return verdict === "same"
    }
  }
  return false
}

function isSame(left, right, state) {
  if (left === right) {
    return true
  }
  if (typeof left === "number" && typeof right === "number") {
    return Number.isNaN(left) && Number.isNaN(right)
  }
  if (!isObject(left) || !isObject(right)) {
    return false
  }
  if (state.pairs.some((pair) => pair.left === left && pair.right === right)) {
    return true
  }
  state.pairs.push({ left, right })
  const isEqual = isSameObject(left, right, state)
  state.pairs.pop()
  return isEqual
}

/**
 * Whether two values are equal all the way down: the same primitives, `NaN` equal to `NaN`, and
 * arrays, maps, sets, dates, typed arrays, errors and objects equal when what they hold is. A value
 * that holds itself is compared once.
 *
 * @param left One value.
 * @param right The other.
 * @param options How to compare.
 * @param options.isStrict Whether a key that holds `undefined` counts as a key, and
 *   whether the two must be of one class.
 * @param options.prototypeOf What a value is an instance of, as the host says: two
 *   values are of one class when it gives the same for both.
 * @returns Whether they are equal.
 */
export const isEqual = (left, right, { isStrict, prototypeOf }) => isSame(
  left,
  right,
  { isStrict, prototypeOf, pairs: [{ left: undefined, right: undefined }] },
)
