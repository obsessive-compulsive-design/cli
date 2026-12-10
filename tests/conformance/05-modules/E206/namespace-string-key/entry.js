// expect: E206 missing-export @5:21
import * as ns from "./lib.js"

/** The b. */
export const b = ns["b"]
