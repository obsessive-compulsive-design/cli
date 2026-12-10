// expect: E133 removed-global-or-member @8:34
// expect: E133 removed-global-or-member @11:34
// Generated from ambient/platform/*.toml, not written by hand:
// SJS_UPDATE_SNAPSHOTS=1 cargo test -p sjs-cli --test platform
const abortSignal = new AbortController().signal

/** Use 1. */
export const use1 = [abortSignal.notKept]

/** Use 2. */
export const use2 = [AbortSignal.notKept]
