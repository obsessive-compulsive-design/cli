// expect: E137 missing-property @6:49
// `withPoint` passes its callback a point, which has no `z`.
const withPoint = (f) => f({ x: 1, y: 2 })

/** The depth. */
export const depth = withPoint((point) => point.z)
