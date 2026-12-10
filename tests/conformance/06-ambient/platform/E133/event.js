// expect: E133 removed-global-or-member @8:28
// expect: E133 removed-global-or-member @11:28
// Generated from ambient/platform/*.toml, not written by hand:
// SJS_UPDATE_SNAPSHOTS=1 cargo test -p sjs-cli --test platform
const event = new Event("ready")

/** Use 1. */
export const use1 = [event.notKept]

/** Use 2. */
export const use2 = [Event.notKept]
