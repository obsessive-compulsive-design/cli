// Each module named by its only class, a run of capitals split before its last, and a
// test file: no diagnostic.
import { HTTPClient } from "./http-client.js"
import { Widget } from "./widget.js"
import { XMLHTTPRequest } from "./xmlhttp-request.js"

/** The made. */
export const made = [new Widget(), new HTTPClient(), new XMLHTTPRequest()]
