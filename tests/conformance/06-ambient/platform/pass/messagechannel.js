// Generated from ambient/platform/*.toml, not written by hand:
// SJS_UPDATE_SNAPSHOTS=1 cargo test -p sjs-cli --test platform
const messageChannel = new MessageChannel()

/** Use 1. */
export const use1 = [new MessageChannel()]

/** Use 2. */
export const use2 = [messageChannel.port1]

/** Use 3. */
export const use3 = [messageChannel.port2]
