// expect: E133 removed-global-or-member @6:27
// expect: E133 removed-global-or-member @9:27
// Generated from ambient/globals.toml, not written by hand:
// SJS_UPDATE_SNAPSHOTS=1 cargo test -p sjs-cli --test ambient
/** Use 1. */
export const use1 = [Date.parse]

/** Use 2. */
export const use2 = [Date.notKept]
