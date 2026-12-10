// expect: E160 mixed-exports @13:17
// A class exported in a list is exported: a function goes in a module of its own.
/** A point. */
class Point {}

/**
 * Makes one.
 *
 * @returns The point.
 */
const make = () => new Point()

export { Point, make }
