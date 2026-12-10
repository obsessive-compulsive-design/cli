// expect: E137 missing-property @6:21
import * as ns from "./lib.js"

const KEY = "a"

export const b = ns[KEY]
