// expect: S011 arrow-block-return @9:17 "{ return { a } }" -> "({ a })"
import { a } from "./names.js"

/**
 * G.
 *
 * @returns What it gives.
 */
const g = () => { return { a } }

export { g }
