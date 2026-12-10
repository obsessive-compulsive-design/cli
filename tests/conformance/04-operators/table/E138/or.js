// expect: E138 type-mismatch @39:22
// expect: E138 type-mismatch @42:22
// expect: E138 type-mismatch @45:22
// expect: E138 type-mismatch @48:22
// expect: E138 type-mismatch @51:22
// expect: E138 type-mismatch @54:22
// expect: E138 type-mismatch @57:22
// expect: E138 type-mismatch @60:22
// expect: E138 type-mismatch @63:22
// expect: E138 type-mismatch @66:23
// expect: E138 type-mismatch @69:23
// expect: E138 type-mismatch @72:23
// expect: E138 type-mismatch @75:23
// expect: E138 type-mismatch @78:23
// expect: E138 type-mismatch @81:23
// expect: E138 type-mismatch @84:23
// expect: E138 type-mismatch @87:23
// expect: E138 type-mismatch @90:23
// expect: E138 type-mismatch @93:23
// expect: E138 type-mismatch @96:23
// expect: E138 type-mismatch @99:23
// expect: E138 type-mismatch @102:23
// expect: E138 type-mismatch @105:23
// expect: E138 type-mismatch @108:23
// expect: E138 type-mismatch @111:31
// expect: E138 type-mismatch @114:31
// expect: E138 type-mismatch @117:31
// expect: E138 type-mismatch @120:31
// expect: E138 type-mismatch @123:31
// expect: E138 type-mismatch @126:23
// expect: E138 type-mismatch @129:23
// expect: E138 type-mismatch @132:23
// expect: E138 type-mismatch @135:23
// expect: E138 type-mismatch @138:23
// expect: E138 type-mismatch @141:23
// Generated from the table of SPEC.md §4.1, not written by hand:
// SJS_UPDATE_SNAPSHOTS=1 cargo test -p sjs-cli --test operators
/** Use 1. */
export const use1 = [1.5 || 1.5]

/** Use 2. */
export const use2 = [1.5 || 1]

/** Use 3. */
export const use3 = [1.5 || 2n]

/** Use 4. */
export const use4 = [1.5 || "a"]

/** Use 5. */
export const use5 = [1.5 || true]

/** Use 6. */
export const use6 = [1.5 || undefined]

/** Use 7. */
export const use7 = [1 || 1.5]

/** Use 8. */
export const use8 = [1 || 1]

/** Use 9. */
export const use9 = [1 || 2n]

/** Use 10. */
export const use10 = [1 || "a"]

/** Use 11. */
export const use11 = [1 || true]

/** Use 12. */
export const use12 = [1 || undefined]

/** Use 13. */
export const use13 = [2n || 1.5]

/** Use 14. */
export const use14 = [2n || 1]

/** Use 15. */
export const use15 = [2n || 2n]

/** Use 16. */
export const use16 = [2n || "a"]

/** Use 17. */
export const use17 = [2n || true]

/** Use 18. */
export const use18 = [2n || undefined]

/** Use 19. */
export const use19 = ["a" || 1.5]

/** Use 20. */
export const use20 = ["a" || 1]

/** Use 21. */
export const use21 = ["a" || 2n]

/** Use 22. */
export const use22 = ["a" || "a"]

/** Use 23. */
export const use23 = ["a" || true]

/** Use 24. */
export const use24 = ["a" || undefined]

/** Use 25. */
export const use25 = [true || 1.5]

/** Use 26. */
export const use26 = [true || 1]

/** Use 27. */
export const use27 = [true || 2n]

/** Use 28. */
export const use28 = [true || "a"]

/** Use 29. */
export const use29 = [true || undefined]

/** Use 30. */
export const use30 = [undefined || 1.5]

/** Use 31. */
export const use31 = [undefined || 1]

/** Use 32. */
export const use32 = [undefined || 2n]

/** Use 33. */
export const use33 = [undefined || "a"]

/** Use 34. */
export const use34 = [undefined || true]

/** Use 35. */
export const use35 = [undefined || undefined]
