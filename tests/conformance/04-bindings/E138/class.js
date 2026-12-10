// expect: E138 type-mismatch @6:1
// A class declaration is a constant binding.
/** A queue. */
class Queue {}

Queue = undefined

export { Queue }
