// expect: E206 missing-export @2:18
import { A as a, b } from "./lib.js"

/** The sum. */
export const sum = a + b
