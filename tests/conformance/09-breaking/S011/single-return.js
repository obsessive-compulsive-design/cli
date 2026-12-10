// expect: S011 arrow-block-return @9:17 "{ return a }" -> "a"
import { a } from "./names.js"

/**
 * F.
 *
 * @returns What it gives.
 */
const f = () => { return a }

export { f }
