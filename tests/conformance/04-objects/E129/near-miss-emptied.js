// A key is emptied by assigning `undefined` to it, which is what replaces `delete`:
// the shape keeps the key, and what it holds is told from `undefined` when it is read:
// no diagnostic.
export function forget(flag) {
  const session = { user: "a", token: flag ? "t" : "u" }
  session.token = undefined
  return session.token === undefined ? session.user : session.token
}
