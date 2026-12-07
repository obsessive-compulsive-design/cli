// expect: E138 type-mismatch @5:22
// A JSON module is `unknown`, whatever its file holds: an array is told to be one.
import names from "./data.json" with { type: "json" }

export const count = names.length
