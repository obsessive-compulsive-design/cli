// Each name in the case of what it names; an acronym in camelCase; the keys of an object
// as they are; a name kept with `_`: no diagnostic.
const MAX = 1

const MAX_SIZE = 2.5

const GREETING = "hello"

const config = Object.freeze({ MAX, "max-size": MAX_SIZE })

const urlPattern = /^https:/v

let count = 0

class HTTPClient {
  baseUrl = GREETING

  #retryCount = MAX

  retries() {
    return this.#retryCount
  }
}

/**
 * Parse url.
 *
 * @param text The text.
 * @param _unused The unused.
 * @returns What it gives.
 */
export function parseURL(text, _unused) {
  count += 1
  return urlPattern.test(text) ? new HTTPClient() : undefined
}

/** The report. */
export const report = [config, count]
