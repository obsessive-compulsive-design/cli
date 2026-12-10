// expect: E137 missing-property @30:20
// expect: E121 constant-condition @44:12
// expect: E121 constant-condition @60:12
// expect: E137 missing-property @75:20
// expect: E121 constant-condition @90:10
// expect: E137 missing-property @104:18
// expect: E137 missing-property @115:37
// expect: E121 constant-condition @126:29
// expect: E121 constant-condition @137:33
// expect: E137 missing-property @148:41
// expect: E137 missing-property @159:43
// expect: E121 constant-condition @170:35
// expect: E121 constant-condition @181:35
// expect: E137 missing-property @192:43
// expect: E137 missing-property @204:20
// expect: E121 constant-condition @218:12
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
  const subject = /a/v.exec(flag ? "a" : "b")
  if (subject === null) {
    return subject.index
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
  const subject = /a/v.exec(flag ? "a" : "b")
  if (subject !== null) {
    return subject ?? 0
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
  const subject = /a/v.exec(flag ? "a" : "b")
  if (subject === null) {
    return 0
  } else {
    return subject ?? 0
  }
}

/**
 * Uses the subject where a test of it stands.
 *
 * @param flag Which of its values the subject is.
 * @returns What the use gives.
 */
export function inElseNegated(flag) {
  const subject = /a/v.exec(flag ? "a" : "b")
  if (subject !== null) {
    return 0
  } else {
    return subject.index
  }
}

/**
 * Uses the subject where a test of it stands.
 *
 * @param flag Which of its values the subject is.
 * @returns What the use gives.
 */
export function afterReturn(flag) {
  const subject = /a/v.exec(flag ? "a" : "b")
  if (subject === null) {
    return 0
  }
  return subject ?? 0
}

/**
 * Uses the subject where a test of it stands.
 *
 * @param flag Which of its values the subject is.
 * @returns What the use gives.
 */
export function afterReturnNegated(flag) {
  const subject = /a/v.exec(flag ? "a" : "b")
  if (subject !== null) {
    return 0
  }
  return subject.index
}

/**
 * Uses the subject where a test of it stands.
 *
 * @param flag Which of its values the subject is.
 * @returns What the use gives.
 */
export function inThen(flag) {
  const subject = /a/v.exec(flag ? "a" : "b")
  return subject === null ? subject.index : 0
}

/**
 * Uses the subject where a test of it stands.
 *
 * @param flag Which of its values the subject is.
 * @returns What the use gives.
 */
export function inThenNegated(flag) {
  const subject = /a/v.exec(flag ? "a" : "b")
  return subject !== null ? subject ?? 0 : 0
}

/**
 * Uses the subject where a test of it stands.
 *
 * @param flag Which of its values the subject is.
 * @returns What the use gives.
 */
export function inOtherwise(flag) {
  const subject = /a/v.exec(flag ? "a" : "b")
  return subject === null ? 0 : subject ?? 0
}

/**
 * Uses the subject where a test of it stands.
 *
 * @param flag Which of its values the subject is.
 * @returns What the use gives.
 */
export function inOtherwiseNegated(flag) {
  const subject = /a/v.exec(flag ? "a" : "b")
  return subject !== null ? 0 : subject.index
}

/**
 * Uses the subject where a test of it stands.
 *
 * @param flag Which of its values the subject is.
 * @returns What the use gives.
 */
export function afterAnd(flag) {
  const subject = /a/v.exec(flag ? "a" : "b")
  return subject === null && isIt(subject.index, 0)
}

/**
 * Uses the subject where a test of it stands.
 *
 * @param flag Which of its values the subject is.
 * @returns What the use gives.
 */
export function afterAndNegated(flag) {
  const subject = /a/v.exec(flag ? "a" : "b")
  return subject !== null && isIt(subject ?? 0, 0)
}

/**
 * Uses the subject where a test of it stands.
 *
 * @param flag Which of its values the subject is.
 * @returns What the use gives.
 */
export function afterOr(flag) {
  const subject = /a/v.exec(flag ? "a" : "b")
  return subject === null || isIt(subject ?? 0, 0)
}

/**
 * Uses the subject where a test of it stands.
 *
 * @param flag Which of its values the subject is.
 * @returns What the use gives.
 */
export function afterOrNegated(flag) {
  const subject = /a/v.exec(flag ? "a" : "b")
  return subject !== null || isIt(subject.index, 0)
}

/**
 * Uses the subject where a test of it stands.
 *
 * @param flag Which of its values the subject is.
 * @returns What the use gives.
 */
export function inWhile(flag) {
  const subject = /a/v.exec(flag ? "a" : "b")
  while (subject === null) {
    return subject.index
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
  const subject = /a/v.exec(flag ? "a" : "b")
  while (subject !== null) {
    return subject ?? 0
  }
  return 0
}
