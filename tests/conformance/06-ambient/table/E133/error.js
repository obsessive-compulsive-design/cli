// expect: E133 removed-global-or-member @6:28
// expect: E133 removed-global-or-member @9:28
// Generated from ambient/globals.toml, not written by hand:
// SJS_UPDATE_SNAPSHOTS=1 cargo test -p sjs-cli --test ambient
/** Use 1. */
export const use1 = [Error.captureStackTrace]

/** Use 2. */
export const use2 = [Error.notKept]
