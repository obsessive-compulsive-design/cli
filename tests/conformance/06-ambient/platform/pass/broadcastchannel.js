// Generated from ambient/platform/*.toml, not written by hand:
// SJS_UPDATE_SNAPSHOTS=1 cargo test -p sjs-cli --test platform
const broadcastChannel = new BroadcastChannel("news")

/** Use 1. */
export const use1 = [new BroadcastChannel("a")]

/** Use 2. */
export const use2 = [broadcastChannel.name]

/** Use 3. */
export const use3 = [broadcastChannel.postMessage(1)]

/** Use 4. */
export const use4 = [broadcastChannel.close()]

/** Use 5. */
export const use5 = [broadcastChannel.addEventListener("a", () => undefined)]

/** Use 6. */
export const use6 = [broadcastChannel.removeEventListener("a", () => undefined)]
