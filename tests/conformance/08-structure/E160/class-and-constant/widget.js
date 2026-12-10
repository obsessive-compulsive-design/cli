// expect: E160 mixed-exports @9:14
// A module that exports a class exports nothing else.
/** A widget. */
export class Widget {
  size = 1
}

/** The most of them. */
export const LIMIT = 10
