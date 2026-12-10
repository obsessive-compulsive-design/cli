// Generated from ambient/platform/*.toml, not written by hand:
// SJS_UPDATE_SNAPSHOTS=1 cargo test -p sjs-cli --test platform
const transformStream = new TransformStream()

export const use1 = [new TransformStream()]

export const use2 = [transformStream.readable]

export const use3 = [transformStream.writable]
