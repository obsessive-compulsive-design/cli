// `src/orphan.js` is beneath `./src` and nothing the root imports reaches it.
import { U as u } from "./src/used.js"

export const e = u
