// expect: E137 missing-property @34:18
// expect: E137 missing-property @48:18
// expect: E137 missing-property @64:18
// expect: E137 missing-property @79:18
// expect: E137 missing-property @94:16
// expect: E137 missing-property @108:16
// expect: E137 missing-property @119:34
// expect: E137 missing-property @130:34
// expect: E137 missing-property @141:38
// expect: E137 missing-property @152:38
// expect: E137 missing-property @163:40
// expect: E137 missing-property @174:40
// expect: E137 missing-property @185:40
// expect: E137 missing-property @196:40
// expect: E137 missing-property @208:18
// expect: E137 missing-property @222:18
// Generated, not written by hand:
// SJS_UPDATE_SNAPSHOTS=1 cargo test -p sjs-cli --test narrowing
const isIt = (value, wanted) => value === wanted

const onlyA = Object.freeze({ a: 1 })

const onlyB = Object.freeze({ b: 2 })

/**
 * Uses the subject where a test of it stands.
 *
 * @param flag Which of its values the subject is.
 * @returns What the use gives.
 */
export function inIf(flag) {
  const subject = flag ? "a" : "b"
  if (subject === "a") {
    return onlyB[subject]
  }
  return 2
}

/**
 * Uses the subject where a test of it stands.
 *
 * @param flag Which of its values the subject is.
 * @returns What the use gives.
 */
export function inIfNegated(flag) {
  const subject = flag ? "a" : "b"
  if (subject !== "a") {
    return onlyA[subject]
  }
  return 1
}

/**
 * Uses the subject where a test of it stands.
 *
 * @param flag Which of its values the subject is.
 * @returns What the use gives.
 */
export function inElse(flag) {
  const subject = flag ? "a" : "b"
  if (subject === "a") {
    return 1
  } else {
    return onlyA[subject]
  }
}

/**
 * Uses the subject where a test of it stands.
 *
 * @param flag Which of its values the subject is.
 * @returns What the use gives.
 */
export function inElseNegated(flag) {
  const subject = flag ? "a" : "b"
  if (subject !== "a") {
    return 2
  } else {
    return onlyB[subject]
  }
}

/**
 * Uses the subject where a test of it stands.
 *
 * @param flag Which of its values the subject is.
 * @returns What the use gives.
 */
export function afterReturn(flag) {
  const subject = flag ? "a" : "b"
  if (subject === "a") {
    return 1
  }
  return onlyA[subject]
}

/**
 * Uses the subject where a test of it stands.
 *
 * @param flag Which of its values the subject is.
 * @returns What the use gives.
 */
export function afterReturnNegated(flag) {
  const subject = flag ? "a" : "b"
  if (subject !== "a") {
    return 2
  }
  return onlyB[subject]
}

/**
 * Uses the subject where a test of it stands.
 *
 * @param flag Which of its values the subject is.
 * @returns What the use gives.
 */
export function inThen(flag) {
  const subject = flag ? "a" : "b"
  return subject === "a" ? onlyB[subject] : 2
}

/**
 * Uses the subject where a test of it stands.
 *
 * @param flag Which of its values the subject is.
 * @returns What the use gives.
 */
export function inThenNegated(flag) {
  const subject = flag ? "a" : "b"
  return subject !== "a" ? onlyA[subject] : 1
}

/**
 * Uses the subject where a test of it stands.
 *
 * @param flag Which of its values the subject is.
 * @returns What the use gives.
 */
export function inOtherwise(flag) {
  const subject = flag ? "a" : "b"
  return subject === "a" ? 1 : onlyA[subject]
}

/**
 * Uses the subject where a test of it stands.
 *
 * @param flag Which of its values the subject is.
 * @returns What the use gives.
 */
export function inOtherwiseNegated(flag) {
  const subject = flag ? "a" : "b"
  return subject !== "a" ? 2 : onlyB[subject]
}

/**
 * Uses the subject where a test of it stands.
 *
 * @param flag Which of its values the subject is.
 * @returns What the use gives.
 */
export function afterAnd(flag) {
  const subject = flag ? "a" : "b"
  return subject === "a" && isIt(onlyB[subject], 2)
}

/**
 * Uses the subject where a test of it stands.
 *
 * @param flag Which of its values the subject is.
 * @returns What the use gives.
 */
export function afterAndNegated(flag) {
  const subject = flag ? "a" : "b"
  return subject !== "a" && isIt(onlyA[subject], 1)
}

/**
 * Uses the subject where a test of it stands.
 *
 * @param flag Which of its values the subject is.
 * @returns What the use gives.
 */
export function afterOr(flag) {
  const subject = flag ? "a" : "b"
  return subject === "a" || isIt(onlyA[subject], 1)
}

/**
 * Uses the subject where a test of it stands.
 *
 * @param flag Which of its values the subject is.
 * @returns What the use gives.
 */
export function afterOrNegated(flag) {
  const subject = flag ? "a" : "b"
  return subject !== "a" || isIt(onlyB[subject], 2)
}

/**
 * Uses the subject where a test of it stands.
 *
 * @param flag Which of its values the subject is.
 * @returns What the use gives.
 */
export function inWhile(flag) {
  const subject = flag ? "a" : "b"
  while (subject === "a") {
    return onlyB[subject]
  }
  return 2
}

/**
 * Uses the subject where a test of it stands.
 *
 * @param flag Which of its values the subject is.
 * @returns What the use gives.
 */
export function inWhileNegated(flag) {
  const subject = flag ? "a" : "b"
  while (subject !== "a") {
    return onlyA[subject]
  }
  return 1
}
