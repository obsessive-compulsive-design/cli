// Every key is read by what it is given to: by name, as a whole (a generic parameter, a
// function that asks the keys), or through a pattern; a value passed by name may carry
// more: no diagnostic.
function area(shape) {
  return shape.width * shape.height
}

function keep(value) {
  return value
}

function count(record) {
  return Object.keys(record).length + record.width
}

const points = [{ id: 1, tag: "a" }]

points.push({ id: 2, tag: "b" })

const solid = Object.freeze({ width: 1, height: 2, depth: 3 })

/** The results. */
export const results = [
  area({ width: 1, height: 2 }),
  area(solid),
  keep({ anything: 1 }).anything,
  count({ width: 1, other: 2 }),
  points.map(({ tag }) => tag).length,
]
