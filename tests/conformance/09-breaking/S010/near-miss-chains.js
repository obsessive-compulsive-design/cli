// Two calls on one line, three calls one per line, and accesses alone: no diagnostic.
import { a, f } from "./names.js"

/** The x. */
const x = a.b().c()

/** The y. */
const y = a
  .b()
  .c()
  .d()

/** The z. */
const z = a.b.c.d

/** The w. */
const w = f().a().b()

export { x, y, z, w }
