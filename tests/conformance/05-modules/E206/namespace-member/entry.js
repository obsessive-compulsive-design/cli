// expect: E206 missing-export @5:28
import * as ns from "./lib.js"

/** The b. */
export const b = ns.A + ns.b
