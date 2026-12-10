// Whitespace inside a template literal is content: no diagnostic.
import { f } from "./names.js"

const T = `a  

  b  
`

f(T)
