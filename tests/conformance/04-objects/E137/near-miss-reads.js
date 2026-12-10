// A key every member has, a literal key, `?.` on a value that may be absent, and
// the keys of a shape: no diagnostic.
const box = Object.freeze({ width: 1, height: 2, tag: "box" })

const KEY = "height"

let maybe = undefined

maybe = { width: 3 }

export const AREA = box.width * box[KEY]

export const width = maybe?.width

export const SIZE = box.tag.length

export const keys = Object.keys(box)
