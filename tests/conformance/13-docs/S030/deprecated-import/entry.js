// expect: S030 deprecated-call @6:21
// What another module deprecates is deprecated where it is imported.
import { double } from "./lib.js"

/** Four, the old way. */
export const FOUR = double(2)
