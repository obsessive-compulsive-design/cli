// A line inside a template literal or a block comment is content, not indentation.
import { f } from "./names.js"

const T = `
   three spaces
`

/*
   three spaces
 */
f(T)
