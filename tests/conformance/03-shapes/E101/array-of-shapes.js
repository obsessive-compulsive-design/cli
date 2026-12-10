// expect: E101 excess-property @6:22
// Nothing in the file reads `idd` of anything: put into an array of shapes, the key is
// one no reader of the array will find.
const points = [{ id: 1 }]

points.push({ id: 2, idd: 3 })

/** The ids. */
export const ids = points.map((point) => point.id)
