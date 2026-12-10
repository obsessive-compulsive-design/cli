// Generated from ambient/platform/*.toml, not written by hand:
// SJS_UPDATE_SNAPSHOTS=1 cargo test -p sjs-cli --test platform
const uRLPattern = new URLPattern({ pathname: "/:id" })

/** Use 1. */
export const use1 = [new URLPattern()]

/** Use 2. */
export const use2 = [uRLPattern.test()]

/** Use 3. */
export const use3 = [uRLPattern.exec()]

/** Use 4. */
export const use4 = [uRLPattern.protocol]

/** Use 5. */
export const use5 = [uRLPattern.username]

/** Use 6. */
export const use6 = [uRLPattern.password]

/** Use 7. */
export const use7 = [uRLPattern.hostname]

/** Use 8. */
export const use8 = [uRLPattern.port]

/** Use 9. */
export const use9 = [uRLPattern.pathname]

/** Use 10. */
export const use10 = [uRLPattern.search]

/** Use 11. */
export const use11 = [uRLPattern.hash]

/** Use 12. */
export const use12 = [uRLPattern.hasRegExpGroups]
