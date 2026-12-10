// expect: E152 file-name @8:1
// A run of capitals is split before its last: `HTTPClient` is `http-client.js`.
/**
 * A http client.
 *
 * @field retries The retries.
 */
export class HTTPClient {
  retries = 1
}
