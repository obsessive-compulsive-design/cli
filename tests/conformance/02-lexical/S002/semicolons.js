// expect: S002 semicolon @5:12 ";" -> ""
// expect: S002 semicolon @6:18 ";" -> ""
// Every semicolon is style: the canonical layout has none (SPEC.md §9.2).
/** The a. */
const A = 1;
export { A as a };
