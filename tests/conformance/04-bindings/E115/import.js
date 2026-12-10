// expect: E115 unused-binding @3:17
// Nothing reads `size`.
import { scale, size } from "./size.js"

/** The kept. */
export const kept = scale
