// expect: E133 removed-global-or-member @8:30
// expect: E133 removed-global-or-member @11:30
// Generated from ambient/platform/*.toml, not written by hand:
// SJS_UPDATE_SNAPSHOTS=1 cargo test -p sjs-cli --test platform
const request = new Request("https://example.com/")

/** Use 1. */
export const use1 = [request.notKept]

/** Use 2. */
export const use2 = [Request.notKept]
