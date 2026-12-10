// Generated from ambient/platform/*.toml, not written by hand:
// SJS_UPDATE_SNAPSHOTS=1 cargo test -p sjs-cli --test platform
const formData = new FormData()

/** Use 1. */
export const use1 = [new FormData()]

/** Use 2. */
export const use2 = [formData.append("a", "a")]

/** Use 3. */
export const use3 = [formData.delete("a")]

/** Use 4. */
export const use4 = [formData.get("a")]

/** Use 5. */
export const use5 = [formData.getAll("a")]

/** Use 6. */
export const use6 = [formData.has("a")]

/** Use 7. */
export const use7 = [formData.set("a", "a")]

/** Use 8. */
export const use8 = [formData.entries()]

/** Use 9. */
export const use9 = [formData.keys()]

/** Use 10. */
export const use10 = [formData.values()]

/** Use 11. */
export const use11 = [formData.forEach(() => undefined)]

/** Use 12. */
export const use12 = [[...formData]]
