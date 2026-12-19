/**
 * Makes the counter component: a count, a button that adds to it and one that starts it over. Its
 * host is told of every count.
 *
 * @param options What the host gives of React.
 * @param options.h Makes an element of a type, with its properties and its children.
 * @param options.useState Keeps a value from one rendering to the next.
 * @param options.useEffect Runs after a rendering in which what it depends on changed.
 * @param options.fragment The type of an element that is only its children: `React.Fragment`.
 * @returns The component.
 */
export const createCounter = ({ h, useState, useEffect, fragment }) => {
  const counter = ({ start, onCount }) => {
    const { value: count, set: setCount } = useState(start)
    useEffect(
      () => {
        onCount(count)
      },
      [count],
    )
    return h(
      fragment,
      {},
      [
        h("output", {}, [String(count)]),
        h("button", { onClick: () => setCount(count + 1) }, ["more"]),
        h("button", { onClick: () => setCount(start) }, ["start over"]),
      ],
    )
  }
  return counter
}
