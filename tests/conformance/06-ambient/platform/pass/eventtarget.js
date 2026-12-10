// Generated from ambient/platform/*.toml, not written by hand:
// SJS_UPDATE_SNAPSHOTS=1 cargo test -p sjs-cli --test platform
const eventTarget = new EventTarget()

const event = new Event("ready")

/** Use 1. */
export const use1 = [new EventTarget()]

/** Use 2. */
export const use2 = [eventTarget.addEventListener("a", () => undefined)]

/** Use 3. */
export const use3 = [eventTarget.removeEventListener("a", () => undefined)]

/** Use 4. */
export const use4 = [eventTarget.dispatchEvent(event)]
