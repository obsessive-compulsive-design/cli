// A shape, `undefined` and a union of the two spread: no diagnostic.
const base = Object.freeze({ size: 0 })

let maybe = undefined

maybe = { depth: 1 }

/** The box. */
export const box = { ...base, ...undefined, ...maybe, width: 1 }
