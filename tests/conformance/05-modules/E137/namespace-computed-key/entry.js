// expect: E137 missing-property @7:21
import * as ns from "./lib.js"

const KEY = "a"

/** The b. */
export const b = ns[KEY]
