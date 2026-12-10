// expect: E402 doc-mismatch @6:4
// `@see` names an export of a module: `./module.js#name`.
/**
 * The most there may be.
 *
 * @see the other limit
 */
export const LIMIT = 10
