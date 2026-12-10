// A key every member has, a literal key, `?.` on a value that may be absent, and
// the keys of a shape: no diagnostic.
const box = Object.freeze({ width: 1, height: 2, tag: "box" })

const KEY = "height"

let maybe = undefined

maybe = { width: 3 }

/** The area. */
export const AREA = box.width * box[KEY]

/** The width. */
export const width = maybe?.width

/** The size. */
export const SIZE = box.tag.length

/** The keys. */
export const keys = Object.keys(box)
