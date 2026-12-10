// expect: E138 type-mismatch @30:20
// expect: E137 missing-property @44:20
// expect: E137 missing-property @60:20
// expect: E138 type-mismatch @75:20
// expect: E137 missing-property @90:18
// expect: E138 type-mismatch @104:18
// expect: E138 type-mismatch @115:48
// expect: E137 missing-property @126:48
// expect: E137 missing-property @137:52
// expect: E138 type-mismatch @148:52
// expect: E138 type-mismatch @159:54
// expect: E137 missing-property @170:54
// expect: E137 missing-property @181:54
// expect: E138 type-mismatch @192:54
// expect: E138 type-mismatch @204:20
// expect: E137 missing-property @218:20
// Generated, not written by hand:
// SJS_UPDATE_SNAPSHOTS=1 cargo test -p sjs-cli --test narrowing
const isIt = (value, wanted) => value === wanted

/**
 * Uses the subject where a test of it stands.
 *
 * @param flag Which of its values the subject is.
 * @returns What the use gives.
 */
export function inIf(flag) {
  const subject = flag ? "a" : 1
  if (typeof subject === "string") {
    return subject + 1
  }
  return 0
}

/**
 * Uses the subject where a test of it stands.
 *
 * @param flag Which of its values the subject is.
 * @returns What the use gives.
 */
export function inIfNegated(flag) {
  const subject = flag ? "a" : 1
  if (typeof subject !== "string") {
    return subject.length
  }
  return 0
}

/**
 * Uses the subject where a test of it stands.
 *
 * @param flag Which of its values the subject is.
 * @returns What the use gives.
 */
export function inElse(flag) {
  const subject = flag ? "a" : 1
  if (typeof subject === "string") {
    return 0
  } else {
    return subject.length
  }
}

/**
 * Uses the subject where a test of it stands.
 *
 * @param flag Which of its values the subject is.
 * @returns What the use gives.
 */
export function inElseNegated(flag) {
  const subject = flag ? "a" : 1
  if (typeof subject !== "string") {
    return 0
  } else {
    return subject + 1
  }
}

/**
 * Uses the subject where a test of it stands.
 *
 * @param flag Which of its values the subject is.
 * @returns What the use gives.
 */
export function afterReturn(flag) {
  const subject = flag ? "a" : 1
  if (typeof subject === "string") {
    return 0
  }
  return subject.length
}

/**
 * Uses the subject where a test of it stands.
 *
 * @param flag Which of its values the subject is.
 * @returns What the use gives.
 */
export function afterReturnNegated(flag) {
  const subject = flag ? "a" : 1
  if (typeof subject !== "string") {
    return 0
  }
  return subject + 1
}

/**
 * Uses the subject where a test of it stands.
 *
 * @param flag Which of its values the subject is.
 * @returns What the use gives.
 */
export function inThen(flag) {
  const subject = flag ? "a" : 1
  return typeof subject === "string" ? subject + 1 : 0
}

/**
 * Uses the subject where a test of it stands.
 *
 * @param flag Which of its values the subject is.
 * @returns What the use gives.
 */
export function inThenNegated(flag) {
  const subject = flag ? "a" : 1
  return typeof subject !== "string" ? subject.length : 0
}

/**
 * Uses the subject where a test of it stands.
 *
 * @param flag Which of its values the subject is.
 * @returns What the use gives.
 */
export function inOtherwise(flag) {
  const subject = flag ? "a" : 1
  return typeof subject === "string" ? 0 : subject.length
}

/**
 * Uses the subject where a test of it stands.
 *
 * @param flag Which of its values the subject is.
 * @returns What the use gives.
 */
export function inOtherwiseNegated(flag) {
  const subject = flag ? "a" : 1
  return typeof subject !== "string" ? 0 : subject + 1
}

/**
 * Uses the subject where a test of it stands.
 *
 * @param flag Which of its values the subject is.
 * @returns What the use gives.
 */
export function afterAnd(flag) {
  const subject = flag ? "a" : 1
  return typeof subject === "string" && isIt(subject + 1, 0)
}

/**
 * Uses the subject where a test of it stands.
 *
 * @param flag Which of its values the subject is.
 * @returns What the use gives.
 */
export function afterAndNegated(flag) {
  const subject = flag ? "a" : 1
  return typeof subject !== "string" && isIt(subject.length, 0)
}

/**
 * Uses the subject where a test of it stands.
 *
 * @param flag Which of its values the subject is.
 * @returns What the use gives.
 */
export function afterOr(flag) {
  const subject = flag ? "a" : 1
  return typeof subject === "string" || isIt(subject.length, 0)
}

/**
 * Uses the subject where a test of it stands.
 *
 * @param flag Which of its values the subject is.
 * @returns What the use gives.
 */
export function afterOrNegated(flag) {
  const subject = flag ? "a" : 1
  return typeof subject !== "string" || isIt(subject + 1, 0)
}

/**
 * Uses the subject where a test of it stands.
 *
 * @param flag Which of its values the subject is.
 * @returns What the use gives.
 */
export function inWhile(flag) {
  const subject = flag ? "a" : 1
  while (typeof subject === "string") {
    return subject + 1
  }
  return 0
}

/**
 * Uses the subject where a test of it stands.
 *
 * @param flag Which of its values the subject is.
 * @returns What the use gives.
 */
export function inWhileNegated(flag) {
  const subject = flag ? "a" : 1
  while (typeof subject !== "string") {
    return subject.length
  }
  return 0
}
