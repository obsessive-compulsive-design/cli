// expect: E133 removed-global-or-member @19:22
// expect: E133 removed-global-or-member @22:29
// expect: E133 removed-global-or-member @25:29
// expect: E133 removed-global-or-member @28:29
// expect: E133 removed-global-or-member @31:29
// expect: E133 removed-global-or-member @34:29
// expect: E133 removed-global-or-member @37:29
// expect: E133 removed-global-or-member @40:29
// expect: E133 removed-global-or-member @43:29
// expect: E133 removed-global-or-member @46:30
// expect: E133 removed-global-or-member @49:30
// expect: E133 removed-global-or-member @52:30
// expect: E133 removed-global-or-member @55:30
// expect: E133 removed-global-or-member @58:30
// expect: E133 removed-global-or-member @61:30
// Generated from ambient/globals.toml, not written by hand:
// SJS_UPDATE_SNAPSHOTS=1 cargo test -p sjs-cli --test ambient
/** Use 1. */
export const use1 = [Symbol]

/** Use 2. */
export const use2 = [Symbol.for]

/** Use 3. */
export const use3 = [Symbol.hasInstance]

/** Use 4. */
export const use4 = [Symbol.isConcatSpreadable]

/** Use 5. */
export const use5 = [Symbol.keyFor]

/** Use 6. */
export const use6 = [Symbol.match]

/** Use 7. */
export const use7 = [Symbol.matchAll]

/** Use 8. */
export const use8 = [Symbol.replace]

/** Use 9. */
export const use9 = [Symbol.search]

/** Use 10. */
export const use10 = [Symbol.species]

/** Use 11. */
export const use11 = [Symbol.split]

/** Use 12. */
export const use12 = [Symbol.toPrimitive]

/** Use 13. */
export const use13 = [Symbol.toStringTag]

/** Use 14. */
export const use14 = [Symbol.unscopables]

/** Use 15. */
export const use15 = [Symbol.notKept]
