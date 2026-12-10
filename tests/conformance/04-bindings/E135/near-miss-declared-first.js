// Each of these runs after what it names is declared.
function total() {
  return RATE
}

const RATE = 2

export const LATER = total()

export const lazy = () => AFTER

export { AFTER as after }

const AFTER = hoisted()

function hoisted() {
  return 1
}

export const area = (width, height = width) => height * width

export class Tree {
  static root = new Tree()

  grow() {
    return [Tree, LAST]
  }
}

const LAST = 1

export const [HEAD, NEXT = HEAD] = [LAST]
