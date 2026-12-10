// expect: E138 type-mismatch @6:10
// A `WeakMap` holds its keys weakly: a key is an object, never a string.
/** The seen. */
const seen = new WeakMap()

seen.set("first", 1)

export { seen }
