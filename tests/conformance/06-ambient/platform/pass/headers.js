// Generated from ambient/platform/*.toml, not written by hand:
// SJS_UPDATE_SNAPSHOTS=1 cargo test -p sjs-cli --test platform
const headers = new Headers()

/** Use 1. */
export const use1 = [new Headers()]

/** Use 2. */
export const use2 = [headers.append("a", "a")]

/** Use 3. */
export const use3 = [headers.delete("a")]

/** Use 4. */
export const use4 = [headers.get("a")]

/** Use 5. */
export const use5 = [headers.getSetCookie()]

/** Use 6. */
export const use6 = [headers.has("a")]

/** Use 7. */
export const use7 = [headers.set("a", "a")]

/** Use 8. */
export const use8 = [headers.entries()]

/** Use 9. */
export const use9 = [headers.keys()]

/** Use 10. */
export const use10 = [headers.values()]

/** Use 11. */
export const use11 = [headers.forEach(() => undefined)]

/** Use 12. */
export const use12 = [[...headers]]
