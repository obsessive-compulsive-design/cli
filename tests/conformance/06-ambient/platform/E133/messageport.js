// expect: E133 removed-global-or-member @7:34
// expect: E133 removed-global-or-member @9:34
// Generated from ambient/platform/*.toml, not written by hand:
// SJS_UPDATE_SNAPSHOTS=1 cargo test -p sjs-cli --test platform
const messagePort = new MessageChannel().port1

export const use1 = [messagePort.notKept]

export const use2 = [MessagePort.notKept]
