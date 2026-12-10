// expect: E133 removed-global-or-member @8:39
// expect: E133 removed-global-or-member @11:39
// Generated from ambient/platform/*.toml, not written by hand:
// SJS_UPDATE_SNAPSHOTS=1 cargo test -p sjs-cli --test platform
const broadcastChannel = new BroadcastChannel("news")

/** Use 1. */
export const use1 = [broadcastChannel.notKept]

/** Use 2. */
export const use2 = [BroadcastChannel.notKept]
