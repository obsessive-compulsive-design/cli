// Generated from ambient/platform/*.toml, not written by hand:
// SJS_UPDATE_SNAPSHOTS=1 cargo test -p sjs-cli --test platform
const event = new Event("ready")

/** Use 1. */
export const use1 = [new Event("a")]

/** Use 2. */
export const use2 = [event.type]

/** Use 3. */
export const use3 = [event.target]

/** Use 4. */
export const use4 = [event.currentTarget]

/** Use 5. */
export const use5 = [event.composedPath()]

/** Use 6. */
export const use6 = [event.eventPhase]

/** Use 7. */
export const use7 = [event.stopPropagation()]

/** Use 8. */
export const use8 = [event.stopImmediatePropagation()]

/** Use 9. */
export const use9 = [event.bubbles]

/** Use 10. */
export const use10 = [event.cancelable]

/** Use 11. */
export const use11 = [event.preventDefault()]

/** Use 12. */
export const use12 = [event.defaultPrevented]

/** Use 13. */
export const use13 = [event.composed]

/** Use 14. */
export const use14 = [event.isTrusted]

/** Use 15. */
export const use15 = [event.timeStamp]
