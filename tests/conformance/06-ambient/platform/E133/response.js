// expect: E133 removed-global-or-member @8:31
// expect: E133 removed-global-or-member @11:31
// Generated from ambient/platform/*.toml, not written by hand:
// SJS_UPDATE_SNAPSHOTS=1 cargo test -p sjs-cli --test platform
const response = new Response("body")

/** Use 1. */
export const use1 = [response.notKept]

/** Use 2. */
export const use2 = [Response.notKept]
