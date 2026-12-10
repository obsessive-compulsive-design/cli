// expect: E138 type-mismatch @6:22
// A JSON module is `unknown`, whatever its file holds: an array is told to be one.
import names from "./data.json" with { type: "json" }

/** The count. */
export const count = names.length
