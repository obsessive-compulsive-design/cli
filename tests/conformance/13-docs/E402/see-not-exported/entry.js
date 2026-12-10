// expect: E402 doc-mismatch @8:4
// The module is there, and exports no such name.
import { LOW } from "./other.js"

/**
 * The most there may be.
 *
 * @see ./other.js#HIGH
 */
export const LIMIT = LOW + 9
