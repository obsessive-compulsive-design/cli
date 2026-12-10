// expect: E107 block-shadow @11:14
// The loop is in the function whose parameter is `item`.
/**
 * Each.
 *
 * @param item The item.
 * @param items The items.
 * @returns What it gives.
 */
export const each = (item, items) => {
  for (const item of items) {
    console.log(item)
  }
  return item
}
