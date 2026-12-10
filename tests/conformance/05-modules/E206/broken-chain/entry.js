// `one.js` does export `a`; the finding is where the chain breaks, in `one.js`.
import { a } from "./one.js"

/** The b. */
export const b = a
