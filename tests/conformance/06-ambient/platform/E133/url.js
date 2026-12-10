// expect: E133 removed-global-or-member @8:26
// expect: E133 removed-global-or-member @11:26
// Generated from ambient/platform/*.toml, not written by hand:
// SJS_UPDATE_SNAPSHOTS=1 cargo test -p sjs-cli --test platform
const uRL = new URL("https://example.com/")

/** Use 1. */
export const use1 = [uRL.notKept]

/** Use 2. */
export const use2 = [URL.notKept]
