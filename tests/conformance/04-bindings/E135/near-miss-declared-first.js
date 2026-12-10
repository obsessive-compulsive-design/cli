// Each of these runs after what it names is declared.
function total() {
  return RATE
}

const RATE = 2

/** The later. */
export const LATER = total()

/**
 * Lazy.
 *
 * @returns What it gives.
 */
export const lazy = () => AFTER

export { AFTER as after }

/** The after. */
const AFTER = hoisted()

function hoisted() {
  return 1
}

/**
 * Area.
 *
 * @param width The width.
 * @param height The height.
 * @returns What it gives.
 */
export const area = (width, height = width) => height * width

/** A tree. */
class Tree {
  static root = new Tree()

  grow() {
    return [Tree, LAST]
  }
}

const LAST = 1

/** The head and the next. */
export const [HEAD, NEXT = HEAD] = [LAST]

console.log(new Tree())
