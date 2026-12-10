/**
 * How a value reads in the message of a failed expectation.
 */

const DEPTH = 3

const isObject = (value) => typeof value === "object" && value !== null

const listOf = (items, depth) => items.map((item) => showAt(item, depth + 1)).join(", ")

const pairOf = ([key, value], depth) => `${showAt(key, depth + 1)} => ${showAt(value, depth + 1)}`

function showBuiltIn(value, depth) {
  if (value instanceof Date) {
    return Number.isNaN(value.getTime()) ? "Date(invalid)" : `Date(${value.toISOString()})`
  }
  if (value instanceof RegExp) {
    return `/${value.source}/${value.flags}`
  }
  if (value instanceof Error) {
    return `${value.name}(${JSON.stringify(value.message)})`
  }
  if (value instanceof Promise) {
    return "Promise"
  }
  if (value instanceof Set) {
    return `Set {${listOf([...value], depth)}}`
  }
  if (value instanceof Map) {
    return `Map {${[...value].map((pair) => pairOf(pair, depth)).join(", ")}}`
  }
  return ""
}

function showObject(value, depth) {
  if (depth > DEPTH) {
    return "…"
  }
  if (Array.isArray(value)) {
    return `[${listOf(value, depth)}]`
  }
  if (ArrayBuffer.isView(value)) {
    return value instanceof DataView
      ? "DataView"
      : `TypedArray [${listOf(Array.from(value), depth)}]`
  }
  const builtIn = showBuiltIn(value, depth)
  if (builtIn !== "") {
    return builtIn
  }
  const keys = Object.keys(value)
  const shown = keys.map((key) => `${key}: ${showAt(value[key], depth + 1)}`).join(", ")
  return keys.length === 0 ? "{}" : `{ ${shown} }`
}

function showAt(value, depth) {
  if (typeof value === "string") {
    return JSON.stringify(value)
  }
  if (typeof value === "bigint") {
    return `${value}n`
  }
  if (typeof value === "function") {
    return "[Function]"
  }
  if (isObject(value)) {
    return showObject(value, depth)
  }
  if (value === 0 && 1 / value < 0) {
    return "-0"
  }
  return String(value)
}

/**
 * A value as a failed expectation prints it: a string in its quotes, a bigint with its `n`, an
 * array, a map, a set, a date, an error and an object with what they hold, three levels down and no
 * further, so that a value that holds itself still prints.
 *
 * @param value The value.
 * @returns How it reads.
 */
export const show = (value) => showAt(value, 0)
