// Generated from ambient/platform/*.toml, not written by hand:
// SJS_UPDATE_SNAPSHOTS=1 cargo test -p sjs-cli --test platform
const textDecoderStream = new TextDecoderStream()

export const use1 = [new TextDecoderStream()]

export const use2 = [textDecoderStream.encoding]

export const use3 = [textDecoderStream.fatal]

export const use4 = [textDecoderStream.ignoreBOM]

export const use5 = [textDecoderStream.readable]

export const use6 = [textDecoderStream.writable]
