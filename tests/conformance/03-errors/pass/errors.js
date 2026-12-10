// An `Error` and a class under it are thrown; what is caught is told to be an `Error`
// before it is read, and thrown on otherwise; a failure a caller is to deal with is a
// result told apart by its `ok`, every case of it: no diagnostic.
class Refusal extends Error {
  code = 7
}

/**
 * Attempt.
 *
 * @param run The run.
 * @returns What it gives.
 */
export function attempt(run) {
  try {
    return run()
  } catch (problem) {
    if (problem instanceof Refusal) {
      return `${problem.message}: ${problem.code}`
    }
    if (problem instanceof Error) {
      return problem.message
    }
    throw problem
  }
}

function parse(text) {
  if (text === "") {
    return { ok: false, error: "empty" }
  }
  return { ok: true, value: text.length }
}

/**
 * Size.
 *
 * @param flag The flag.
 * @returns What it gives.
 */
export function size(flag) {
  const result = parse(flag ? "text" : "")
  switch (result.ok) {
    case true: {
      return result.value
    }
    case false: {
      throw new Refusal(result.error)
    }
  }
}
