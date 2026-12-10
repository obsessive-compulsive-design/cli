// expect: E205 unresolved-import @4:24
// A JSON module is imported statically, with `with { type: "json" }`.
/** The c. */
const c = await import("./c.json")

export { c }
