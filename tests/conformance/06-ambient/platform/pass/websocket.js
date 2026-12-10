// Generated from ambient/platform/*.toml, not written by hand:
// SJS_UPDATE_SNAPSHOTS=1 cargo test -p sjs-cli --test platform
const webSocket = new WebSocket("wss://example.com/")

/** Use 1. */
export const use1 = [new WebSocket("a")]

/** Use 2. */
export const use2 = [webSocket.url]

/** Use 3. */
export const use3 = [webSocket.readyState]

/** Use 4. */
export const use4 = [webSocket.bufferedAmount]

/** Use 5. */
export const use5 = [webSocket.extensions]

/** Use 6. */
export const use6 = [webSocket.protocol]

/** Use 7. */
export const use7 = [webSocket.binaryType]

/** Use 8. */
export const use8 = [webSocket.close()]

/** Use 9. */
export const use9 = [webSocket.send("a")]

/** Use 10. */
export const use10 = [webSocket.addEventListener("a", () => undefined)]

/** Use 11. */
export const use11 = [webSocket.removeEventListener("a", () => undefined)]
