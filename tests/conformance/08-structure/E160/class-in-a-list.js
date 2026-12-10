// expect: E160 mixed-exports @9:17
// A class exported in a list is exported: a function goes in a module of its own.
/** A point. */
class Point {}

/** Makes one. */
const make = () => new Point()

export { Point, make }
