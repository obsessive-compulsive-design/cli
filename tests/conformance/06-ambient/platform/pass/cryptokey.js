// Generated from ambient/platform/*.toml, not written by hand:
// SJS_UPDATE_SNAPSHOTS=1 cargo test -p sjs-cli --test platform
const cryptoKey = await crypto.subtle.importKey("raw", new Uint8Array(1), "HMAC", true, ["sign"])

/** Use 1. */
export const use1 = [cryptoKey.type]

/** Use 2. */
export const use2 = [cryptoKey.extractable]

/** Use 3. */
export const use3 = [cryptoKey.algorithm]

/** Use 4. */
export const use4 = [cryptoKey.usages]
