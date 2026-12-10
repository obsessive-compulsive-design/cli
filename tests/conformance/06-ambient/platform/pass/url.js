// Generated from ambient/platform/*.toml, not written by hand:
// SJS_UPDATE_SNAPSHOTS=1 cargo test -p sjs-cli --test platform
const uRL = new URL("https://example.com/")

/** Use 1. */
export const use1 = [new URL("a")]

/** Use 2. */
export const use2 = [URL.parse("a")]

/** Use 3. */
export const use3 = [URL.canParse("a")]

/** Use 4. */
export const use4 = [uRL.href]

/** Use 5. */
export const use5 = [uRL.origin]

/** Use 6. */
export const use6 = [uRL.protocol]

/** Use 7. */
export const use7 = [uRL.username]

/** Use 8. */
export const use8 = [uRL.password]

/** Use 9. */
export const use9 = [uRL.host]

/** Use 10. */
export const use10 = [uRL.hostname]

/** Use 11. */
export const use11 = [uRL.port]

/** Use 12. */
export const use12 = [uRL.pathname]

/** Use 13. */
export const use13 = [uRL.search]

/** Use 14. */
export const use14 = [uRL.searchParams]

/** Use 15. */
export const use15 = [uRL.hash]

/** Use 16. */
export const use16 = [uRL.toJSON()]

/** Use 17. */
export const use17 = [uRL.toString()]
