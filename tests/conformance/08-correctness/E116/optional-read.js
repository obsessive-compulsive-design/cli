// expect: E116 unused-expression @5:1
// `?.` on a read is a read still.
const report = Math.random() < 0.5 ? "text" : undefined

report?.length

/** The kept. */
export const kept = report
