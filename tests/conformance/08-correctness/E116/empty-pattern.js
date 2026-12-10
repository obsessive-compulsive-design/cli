// expect: E116 unused-expression @5:7
// A pattern that names nothing takes nothing from the value.
const point = Object.freeze({ x: 1 })

const {} = point

/** The kept. */
export const kept = point
