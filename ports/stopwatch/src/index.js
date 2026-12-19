/**
 * Makes the stopwatch component: the time it has run, a button that starts and stops it and one
 * that clears it. While it runs, its host calls it back at every step.
 *
 * @param options What the host gives of React.
 * @param options.h Makes an element of a type, with its properties and its children.
 * @param options.useState Keeps a value from one rendering to the next.
 * @param options.useEffect Runs after a rendering in which what it depends on changed.
 * @param options.fragment The type of an element that is only its children: `React.Fragment`.
 * @returns The component.
 */
export const createStopwatch = ({ h, useState, useEffect, fragment }) => {
  const stopwatch = ({ step, every, startTicks, isStarted }) => {
    const { value: ticks, set: setTicks } = useState(startTicks)
    const { value: isRunning, set: setRunning } = useState(isStarted)
    useEffect(
      () => {
        if (!isRunning) {
          return () => undefined
        }
        return every(() => setTicks((before) => before + 1), step)
      },
      [isRunning, step],
    )
    return h(
      fragment,
      {},
      [
        h("time", {}, [String(ticks * step)]),
        h("button", { onClick: () => setRunning(!isRunning) }, [isRunning ? "stop" : "start"]),
        h("button", { onClick: () => setTicks(() => 0) }, ["clear"]),
      ],
    )
  }
  return stopwatch
}
