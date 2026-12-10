// expect: E133 removed-global-or-member @16:29
// expect: E133 removed-global-or-member @19:29
// expect: E133 removed-global-or-member @22:29
// expect: E133 removed-global-or-member @25:29
// expect: E133 removed-global-or-member @28:29
// expect: E133 removed-global-or-member @31:29
// expect: E133 removed-global-or-member @34:29
// expect: E133 removed-global-or-member @37:29
// expect: E133 removed-global-or-member @40:29
// expect: E133 removed-global-or-member @43:30
// expect: E133 removed-global-or-member @46:30
// expect: E133 removed-global-or-member @49:30
// Generated from ambient/globals.toml, not written by hand:
// SJS_UPDATE_SNAPSHOTS=1 cargo test -p sjs-cli --test ambient
/** Use 1. */
export const use1 = [Object.create]

/** Use 2. */
export const use2 = [Object.defineProperties]

/** Use 3. */
export const use3 = [Object.defineProperty]

/** Use 4. */
export const use4 = [Object.getOwnPropertyDescriptor]

/** Use 5. */
export const use5 = [Object.getOwnPropertyNames]

/** Use 6. */
export const use6 = [Object.getOwnPropertySymbols]

/** Use 7. */
export const use7 = [Object.getPrototypeOf]

/** Use 8. */
export const use8 = [Object.is]

/** Use 9. */
export const use9 = [Object.preventExtensions]

/** Use 10. */
export const use10 = [Object.seal]

/** Use 11. */
export const use11 = [Object.setPrototypeOf]

/** Use 12. */
export const use12 = [Object.notKept]
