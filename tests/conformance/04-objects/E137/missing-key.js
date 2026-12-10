// expect: E137 missing-property @6:26
// `depth` is no key of the shape `box` has.
const box = Object.freeze({ width: 1, height: 2 })

/** The depth. */
export const depth = box.depth
