// expect: S010 method-chain @5:11 "a.b().c().d()" -> "a\n  .b()\n  .c()\n  .d()"
import { a } from "./names.js"

/** The x. */
const x = a.b().c().d()

export { x }
