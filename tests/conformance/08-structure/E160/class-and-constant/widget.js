// expect: E160 mixed-exports @13:14
// A module that exports a class exports nothing else.
/**
 * A widget.
 *
 * @field size The size.
 */
export class Widget {
  size = 1
}

/** The most of them. */
export const LIMIT = 10
