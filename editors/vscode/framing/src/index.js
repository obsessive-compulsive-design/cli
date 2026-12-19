/** The bytes that end the header of a message: a carriage return and a line feed, twice. */
const separator = Object.freeze([13, 10, 13, 10])

/**
 * Where the separator first is in the bytes that have arrived.
 *
 * @param arrived The bytes.
 * @returns The place of its first byte, or -1 when it is not there.
 */
const separatorIn = (arrived) => {
  for (let at = 0; at + separator.length <= arrived.length; at += 1) {
    if (separator.every((byte, step) => arrived[at + step] === byte)) {
      return at
    }
  }
  return -1
}

/**
 * The length a header gives for the body of its message.
 *
 * @param header The header, as text.
 * @returns The length in bytes, or -1 when the header gives none.
 */
const lengthIn = (header) => {
  const given = /content-length: *(\d+)/iv.exec(header)
  const digits = given === null ? undefined : given[1]
  return digits === undefined ? -1 : Number(digits)
}

/**
 * A message as it is written to a language server: a header that says how many bytes the body is,
 * and the body.
 *
 * @param body The body of the message: JSON, as text.
 * @returns The bytes of the header and the body.
 * @example
 * ```js
 * expect(new TextDecoder().decode(frame("{}"))).toBe("Content-Length: 2\r\n\r\n{}")
 * ```
 */
export const frame = (body) => {
  const encoder = new TextEncoder()
  const bytes = encoder.encode(body)
  const header = encoder.encode(`Content-Length: ${bytes.length}\r\n\r\n`)
  const message = new Uint8Array(header.length + bytes.length)
  message.set(header, 0)
  message.set(bytes, header.length)
  return message
}

/**
 * Takes the whole messages off the front of the bytes that have arrived.
 *
 * @param arrived What has arrived and is not read yet.
 * @returns The bodies of the messages that are whole, as text; what is left, of
 *   a message that has not all arrived; and whether a header gave no length, in
 *   which case nothing after it can be read.
 * @example
 * ```js
 * expect(framed(frame("{}")).bodies).toEqual(["{}"])
 * ```
 */
export const framed = (arrived) => {
  const decoder = new TextDecoder()
  const bodies = []
  let rest = arrived
  while (true) {
    const end = separatorIn(rest)
    if (end < 0) {
      return { bodies, rest, broken: false }
    }
    const length = lengthIn(decoder.decode(rest.subarray(0, end)))
    if (length < 0) {
      return { bodies, rest, broken: true }
    }
    const from = end + separator.length
    if (rest.length < from + length) {
      return { bodies, rest, broken: false }
    }
    bodies.push(decoder.decode(rest.subarray(from, from + length)))
    rest = rest.subarray(from + length)
  }
}
