// expect: E133 removed-global-or-member @8:38
// expect: E133 removed-global-or-member @11:38
// Generated from ambient/platform/*.toml, not written by hand:
// SJS_UPDATE_SNAPSHOTS=1 cargo test -p sjs-cli --test platform
const abortController = new AbortController()

/** Use 1. */
export const use1 = [abortController.notKept]

/** Use 2. */
export const use2 = [AbortController.notKept]
