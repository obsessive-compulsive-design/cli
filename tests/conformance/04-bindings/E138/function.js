// expect: E138 type-mismatch @6:1
// A function declaration is a constant binding.
/** Run. */
function run() {}

run = undefined

export { run }
