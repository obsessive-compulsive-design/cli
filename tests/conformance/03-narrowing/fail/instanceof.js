// expect: E137 missing-property @38:20
// expect: E137 missing-property @52:20
// expect: E137 missing-property @68:20
// expect: E137 missing-property @83:20
// expect: E137 missing-property @98:18
// expect: E137 missing-property @112:18
// expect: E137 missing-property @123:46
// expect: E137 missing-property @134:49
// expect: E137 missing-property @145:50
// expect: E137 missing-property @156:53
// expect: E137 missing-property @167:52
// expect: E137 missing-property @178:55
// expect: E137 missing-property @189:52
// expect: E137 missing-property @200:55
// expect: E137 missing-property @212:20
// expect: E137 missing-property @226:20
// Generated, not written by hand:
// SJS_UPDATE_SNAPSHOTS=1 cargo test -p sjs-cli --test narrowing
const isIt = (value, wanted) => value === wanted

class Circle {
  radius = 1
}

class Square {
  side = 2
}

/**
 * Uses the subject where a test of it stands.
 *
 * @param flag Which of its values the subject is.
 * @returns What the use gives.
 */
export function inIf(flag) {
  const subject = flag ? new Circle() : new Square()
  if (subject instanceof Circle) {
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
  const subject = flag ? new Circle() : new Square()
  if (!(subject instanceof Circle)) {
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
  const subject = flag ? new Circle() : new Square()
  if (subject instanceof Circle) {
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
  const subject = flag ? new Circle() : new Square()
  if (!(subject instanceof Circle)) {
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
  const subject = flag ? new Circle() : new Square()
  if (subject instanceof Circle) {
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
  const subject = flag ? new Circle() : new Square()
  if (!(subject instanceof Circle)) {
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
  const subject = flag ? new Circle() : new Square()
  return subject instanceof Circle ? subject.side : 2
}

/**
 * Uses the subject where a test of it stands.
 *
 * @param flag Which of its values the subject is.
 * @returns What the use gives.
 */
export function inThenNegated(flag) {
  const subject = flag ? new Circle() : new Square()
  return !(subject instanceof Circle) ? subject.radius : 1
}

/**
 * Uses the subject where a test of it stands.
 *
 * @param flag Which of its values the subject is.
 * @returns What the use gives.
 */
export function inOtherwise(flag) {
  const subject = flag ? new Circle() : new Square()
  return subject instanceof Circle ? 1 : subject.radius
}

/**
 * Uses the subject where a test of it stands.
 *
 * @param flag Which of its values the subject is.
 * @returns What the use gives.
 */
export function inOtherwiseNegated(flag) {
  const subject = flag ? new Circle() : new Square()
  return !(subject instanceof Circle) ? 2 : subject.side
}

/**
 * Uses the subject where a test of it stands.
 *
 * @param flag Which of its values the subject is.
 * @returns What the use gives.
 */
export function afterAnd(flag) {
  const subject = flag ? new Circle() : new Square()
  return subject instanceof Circle && isIt(subject.side, 2)
}

/**
 * Uses the subject where a test of it stands.
 *
 * @param flag Which of its values the subject is.
 * @returns What the use gives.
 */
export function afterAndNegated(flag) {
  const subject = flag ? new Circle() : new Square()
  return !(subject instanceof Circle) && isIt(subject.radius, 1)
}

/**
 * Uses the subject where a test of it stands.
 *
 * @param flag Which of its values the subject is.
 * @returns What the use gives.
 */
export function afterOr(flag) {
  const subject = flag ? new Circle() : new Square()
  return subject instanceof Circle || isIt(subject.radius, 1)
}

/**
 * Uses the subject where a test of it stands.
 *
 * @param flag Which of its values the subject is.
 * @returns What the use gives.
 */
export function afterOrNegated(flag) {
  const subject = flag ? new Circle() : new Square()
  return !(subject instanceof Circle) || isIt(subject.side, 2)
}

/**
 * Uses the subject where a test of it stands.
 *
 * @param flag Which of its values the subject is.
 * @returns What the use gives.
 */
export function inWhile(flag) {
  const subject = flag ? new Circle() : new Square()
  while (subject instanceof Circle) {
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
  const subject = flag ? new Circle() : new Square()
  while (!(subject instanceof Circle)) {
    return subject.radius
  }
  return 1
}
