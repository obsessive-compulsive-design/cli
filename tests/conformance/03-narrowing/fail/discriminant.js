// expect: E137 missing-property @30:20
// expect: E137 missing-property @44:20
// expect: E137 missing-property @60:20
// expect: E137 missing-property @75:20
// expect: E137 missing-property @90:18
// expect: E137 missing-property @104:18
// expect: E137 missing-property @115:46
// expect: E137 missing-property @126:46
// expect: E137 missing-property @137:50
// expect: E137 missing-property @148:50
// expect: E137 missing-property @159:52
// expect: E137 missing-property @170:52
// expect: E137 missing-property @181:52
// expect: E137 missing-property @192:52
// expect: E137 missing-property @204:20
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
  const subject = flag ? { kind: "circle", radius: 1 } : { kind: "square", side: 2 }
  if (subject.kind === "circle") {
    return subject.side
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
  const subject = flag ? { kind: "circle", radius: 1 } : { kind: "square", side: 2 }
  if (subject.kind !== "circle") {
    return subject.radius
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
  const subject = flag ? { kind: "circle", radius: 1 } : { kind: "square", side: 2 }
  if (subject.kind === "circle") {
    return 1
  } else {
    return subject.radius
  }
}

/**
 * Uses the subject where a test of it stands.
 *
 * @param flag Which of its values the subject is.
 * @returns What the use gives.
 */
export function inElseNegated(flag) {
  const subject = flag ? { kind: "circle", radius: 1 } : { kind: "square", side: 2 }
  if (subject.kind !== "circle") {
    return 2
  } else {
    return subject.side
  }
}

/**
 * Uses the subject where a test of it stands.
 *
 * @param flag Which of its values the subject is.
 * @returns What the use gives.
 */
export function afterReturn(flag) {
  const subject = flag ? { kind: "circle", radius: 1 } : { kind: "square", side: 2 }
  if (subject.kind === "circle") {
    return 1
  }
  return subject.radius
}

/**
 * Uses the subject where a test of it stands.
 *
 * @param flag Which of its values the subject is.
 * @returns What the use gives.
 */
export function afterReturnNegated(flag) {
  const subject = flag ? { kind: "circle", radius: 1 } : { kind: "square", side: 2 }
  if (subject.kind !== "circle") {
    return 2
  }
  return subject.side
}

/**
 * Uses the subject where a test of it stands.
 *
 * @param flag Which of its values the subject is.
 * @returns What the use gives.
 */
export function inThen(flag) {
  const subject = flag ? { kind: "circle", radius: 1 } : { kind: "square", side: 2 }
  return subject.kind === "circle" ? subject.side : 2
}

/**
 * Uses the subject where a test of it stands.
 *
 * @param flag Which of its values the subject is.
 * @returns What the use gives.
 */
export function inThenNegated(flag) {
  const subject = flag ? { kind: "circle", radius: 1 } : { kind: "square", side: 2 }
  return subject.kind !== "circle" ? subject.radius : 1
}

/**
 * Uses the subject where a test of it stands.
 *
 * @param flag Which of its values the subject is.
 * @returns What the use gives.
 */
export function inOtherwise(flag) {
  const subject = flag ? { kind: "circle", radius: 1 } : { kind: "square", side: 2 }
  return subject.kind === "circle" ? 1 : subject.radius
}

/**
 * Uses the subject where a test of it stands.
 *
 * @param flag Which of its values the subject is.
 * @returns What the use gives.
 */
export function inOtherwiseNegated(flag) {
  const subject = flag ? { kind: "circle", radius: 1 } : { kind: "square", side: 2 }
  return subject.kind !== "circle" ? 2 : subject.side
}

/**
 * Uses the subject where a test of it stands.
 *
 * @param flag Which of its values the subject is.
 * @returns What the use gives.
 */
export function afterAnd(flag) {
  const subject = flag ? { kind: "circle", radius: 1 } : { kind: "square", side: 2 }
  return subject.kind === "circle" && isIt(subject.side, 2)
}

/**
 * Uses the subject where a test of it stands.
 *
 * @param flag Which of its values the subject is.
 * @returns What the use gives.
 */
export function afterAndNegated(flag) {
  const subject = flag ? { kind: "circle", radius: 1 } : { kind: "square", side: 2 }
  return subject.kind !== "circle" && isIt(subject.radius, 1)
}

/**
 * Uses the subject where a test of it stands.
 *
 * @param flag Which of its values the subject is.
 * @returns What the use gives.
 */
export function afterOr(flag) {
  const subject = flag ? { kind: "circle", radius: 1 } : { kind: "square", side: 2 }
  return subject.kind === "circle" || isIt(subject.radius, 1)
}

/**
 * Uses the subject where a test of it stands.
 *
 * @param flag Which of its values the subject is.
 * @returns What the use gives.
 */
export function afterOrNegated(flag) {
  const subject = flag ? { kind: "circle", radius: 1 } : { kind: "square", side: 2 }
  return subject.kind !== "circle" || isIt(subject.side, 2)
}

/**
 * Uses the subject where a test of it stands.
 *
 * @param flag Which of its values the subject is.
 * @returns What the use gives.
 */
export function inWhile(flag) {
  const subject = flag ? { kind: "circle", radius: 1 } : { kind: "square", side: 2 }
  while (subject.kind === "circle") {
    return subject.side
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
  const subject = flag ? { kind: "circle", radius: 1 } : { kind: "square", side: 2 }
  while (subject.kind !== "circle") {
    return subject.radius
  }
  return 1
}
