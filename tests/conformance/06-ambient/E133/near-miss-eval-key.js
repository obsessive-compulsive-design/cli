// `eval` after a dot is a key like another, and a union of built-in types has the
// members each of them keeps: no diagnostic.
const settings = Object.fromEntries([["eval", "strict"]])

const IS_FLAG = Math.random() < 0.5

const value = IS_FLAG ? "text" : ["text"]

/** The report. */
export const report = [settings.eval ?? "", value.at(0) ?? "", value.length]
