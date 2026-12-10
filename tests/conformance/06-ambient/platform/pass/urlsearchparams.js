// Generated from ambient/platform/*.toml, not written by hand:
// SJS_UPDATE_SNAPSHOTS=1 cargo test -p sjs-cli --test platform
const uRLSearchParams = new URLSearchParams("a=1")

/** Use 1. */
export const use1 = [new URLSearchParams()]

/** Use 2. */
export const use2 = [uRLSearchParams.size]

/** Use 3. */
export const use3 = [uRLSearchParams.append("a", "a")]

/** Use 4. */
export const use4 = [uRLSearchParams.delete("a")]

/** Use 5. */
export const use5 = [uRLSearchParams.get("a")]

/** Use 6. */
export const use6 = [uRLSearchParams.getAll("a")]

/** Use 7. */
export const use7 = [uRLSearchParams.has("a")]

/** Use 8. */
export const use8 = [uRLSearchParams.set("a", "a")]

/** Use 9. */
export const use9 = [uRLSearchParams.sort()]

/** Use 10. */
export const use10 = [uRLSearchParams.toString()]

/** Use 11. */
export const use11 = [uRLSearchParams.entries()]

/** Use 12. */
export const use12 = [uRLSearchParams.keys()]

/** Use 13. */
export const use13 = [uRLSearchParams.values()]

/** Use 14. */
export const use14 = [uRLSearchParams.forEach(() => undefined)]

/** Use 15. */
export const use15 = [[...uRLSearchParams]]
