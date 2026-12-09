// `eval` after a dot is a key like another, and a union of built-in types has the
// members each of them keeps: no diagnostic.
const settings = Object.fromEntries([["eval", "strict"]])

const flag = Math.random() < 0.5

const value = flag ? "text" : ["text"]

export const report = [settings.eval ?? "", value.at(0) ?? "", value.length]
