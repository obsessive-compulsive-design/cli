// A string literal names the export: no diagnostic.
import * as ns from "./lib.js"

/** The b. */
export const b = ns["A"]
