// expect: E133 removed-global-or-member @8:32
// expect: E133 removed-global-or-member @11:32
// Generated from ambient/platform/*.toml, not written by hand:
// SJS_UPDATE_SNAPSHOTS=1 cargo test -p sjs-cli --test platform
const webSocket = new WebSocket("wss://example.com/")

/** Use 1. */
export const use1 = [webSocket.notKept]

/** Use 2. */
export const use2 = [WebSocket.notKept]
