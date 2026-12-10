// expect: E201 foreign-import @4:24
// `import(…)` follows the static import rules: a relative `.js` path.
/** The m. */
const m = await import("lodash")

export { m }
