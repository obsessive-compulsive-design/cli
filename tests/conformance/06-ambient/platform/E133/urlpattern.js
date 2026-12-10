// expect: E133 removed-global-or-member @8:33
// expect: E133 removed-global-or-member @11:33
// Generated from ambient/platform/*.toml, not written by hand:
// SJS_UPDATE_SNAPSHOTS=1 cargo test -p sjs-cli --test platform
const uRLPattern = new URLPattern({ pathname: "/:id" })

/** Use 1. */
export const use1 = [uRLPattern.notKept]

/** Use 2. */
export const use2 = [URLPattern.notKept]
