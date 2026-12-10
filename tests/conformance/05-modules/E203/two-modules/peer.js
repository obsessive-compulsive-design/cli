// expect: E203 import-cycle @2:19
import { e } from "./entry.js"

/** The p. */
export const p = e
