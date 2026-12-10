// The portability proof (SPEC.md §11.3, STORIES.md US-149): the test files of
// `runtime/` and those of the conformance suite that the checker accepts give the
// same set of results under `sjs test`, Jest, Vitest (`globals: true`) and Bun.
//
//   node scripts/portability.mjs [--sjs <path>] [--tools <directory>]
//
// `--sjs` is the `sjs` to run (default `target/debug/sjs`). `--tools` is a
// directory whose `node_modules` has `jest` and `vitest`; without it they are
// installed into a temporary one. `bun` is to be on the PATH. The exit code is 0
// when the four agree and 1 when they do not, or when a runner could not be run.
//
// The files are copied to a temporary directory and run there: nothing is written
// beside the sources. A result is a test that passed or failed, or a file that
// could not be loaded. A test that was skipped is in no set, and a file with no
// test adds nothing, under any runner. A conformance fixture whose program the
// checker rejects is set aside: the proof is of programs that pass the checker.
// The deliberately failing test of `tests/portability/fails.test.js` must fail
// everywhere, and the comparison is checked against a copy of the results in
// which it is made to pass.

import { execFileSync, spawnSync } from "node:child_process"
import {
  cpSync,
  existsSync,
  mkdtempSync,
  readdirSync,
  readFileSync,
  realpathSync,
  rmSync,
  writeFileSync,
} from "node:fs"
import { tmpdir } from "node:os"
import { dirname, join, relative, resolve } from "node:path"
import { fileURLToPath } from "node:url"

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..")
const option = (name, otherwise) => {
  const at = process.argv.indexOf(name)
  return at < 0 ? otherwise : resolve(process.argv[at + 1])
}
const sjs = option("--sjs", join(root, "target/debug/sjs"))
const work = realpathSync(mkdtempSync(join(tmpdir(), "sjs-portability-")))
const tree = join(work, "tree")
const FAILING = "tests/portability/fails.test.js"
const PROOF = `${FAILING} :: the proof fails on purpose`

// Every file under a directory, by its path from the root.
const walk = (directory) =>
  readdirSync(join(root, directory), { withFileTypes: true }).flatMap((entry) => {
    const path = `${directory}/${entry.name}`
    return entry.isDirectory() ? walk(path) : [path]
  })

const isTest = (path) => path.endsWith(".test.js")
// A fixture that expects an E-code is a program the checker rejects: it is not run.
const isAccepted = (path) => !/^\/\/ expect: E/mv.test(readFileSync(join(root, path), "utf8"))

const conformance = walk("tests/conformance")
const tests = [
  ...walk("runtime").filter(isTest),
  ...conformance.filter((path) => isTest(path) && isAccepted(path)),
  FAILING,
].toSorted()

// The copy: the modules as they are, and of the test files only those that run.
for (const path of [...walk("runtime"), ...conformance, FAILING]) {
  if (!isTest(path) || tests.includes(path)) {
    cpSync(join(root, path), join(tree, path))
  }
}
writeFileSync(join(tree, "package.json"), "{ \"type\": \"module\" }\n")
writeFileSync(
  join(tree, "jest.config.json"),
  JSON.stringify({ testEnvironment: "node", transform: {}, testMatch: ["**/*.test.js"] }),
)

const tools = option("--tools", join(work, "tools"))
if (!existsSync(join(tools, "node_modules/.bin/jest"))) {
  writeFileSync(join(work, "package.json"), "{}\n")
  cpSync(join(work, "package.json"), join(tools, "package.json"))
  execFileSync("npm", ["install", "--no-audit", "--no-fund", "jest", "vitest"], {
    cwd: tools,
    stdio: "ignore",
  })
}

const run = (program, args, env = {}) =>
  spawnSync(program, args, {
    cwd: tree,
    encoding: "utf8",
    env: { ...process.env, ...env },
    maxBuffer: 1 << 28,
  })

const STATUS = {
  pass: "passed",
  fail: "failed",
  timeout: "failed",
  skip: "skipped",
  passed: "passed",
  failed: "failed",
  pending: "skipped",
  skipped: "skipped",
  todo: "skipped",
}

// `sjs test`, a file at a time: each is a program of its own to the checker. A
// conformance fixture the checker rejects with its program is no part of the
// proof, which is of programs that pass the checker: it is set aside, and no
// other runner is given it.
const rejected = []
const underSjs = () => {
  const results = new Set()
  for (const test of [...tests]) {
    const ran = run(sjs, ["test", test, "--no-coverage", "--reporter", "json"])
    if (!ran.stdout.startsWith("{")) {
      if (ran.status !== 1 || !test.startsWith("tests/conformance/")) {
        throw new Error(`sjs test ${test} did not run:\n${ran.stdout}${ran.stderr}`)
      }
      rejected.push(test)
      tests.splice(tests.indexOf(test), 1)
      continue
    }
    for (const file of JSON.parse(ran.stdout).files.filter((file) => file.file === test)) {
      if (file.error !== null) {
        results.add(`${test} :: could not be loaded`)
      }
      for (const { name, status } of file.tests) {
        results.add(`${test} :: ${name} :: ${STATUS[status]}`)
      }
    }
  }
  return results
}

// Jest and Vitest write the same document.
const fromJestDocument = (path, empty) => {
  const results = new Set()
  for (const file of JSON.parse(readFileSync(path, "utf8")).testResults) {
    const test = relative(tree, file.name)
    const isEmpty = file.assertionResults.length === 0
    if (file.status === "failed" && isEmpty && !(file.message ?? "").includes(empty)) {
      results.add(`${test} :: could not be loaded`)
    }
    for (const { fullName, status } of file.assertionResults) {
      results.add(`${test} :: ${fullName} :: ${STATUS[status]}`)
    }
  }
  return results
}

const underJest = () => {
  const out = join(work, "jest.json")
  const args = ["--config", "jest.config.json", "--rootDir", tree, "--json", "--outputFile", out]
  run(join(tools, "node_modules/.bin/jest"), [...args, "--runTestsByPath", ...tests], {
    NODE_OPTIONS: "--experimental-vm-modules",
  })
  return fromJestDocument(out, "must contain at least one test")
}

const underVitest = () => {
  const out = join(work, "vitest.json")
  const args = ["run", "--root", tree, "--globals", "--reporter=json", `--outputFile=${out}`]
  run(join(tools, "node_modules/.bin/vitest"), [...args, "--passWithNoTests", ...tests])
  return fromJestDocument(out, "No test suite found")
}

const unescaped = (text) =>
  text
    .replaceAll("&lt;", "<")
    .replaceAll("&gt;", ">")
    .replaceAll("&quot;", "\"")
    .replaceAll("&apos;", "'")
    .replaceAll("&amp;", "&")

// Bun writes JUnit: a suite for each file, the suites of the file within it.
const underBun = () => {
  const out = join(work, "bun.xml")
  const ran = run(
    "bun",
    ["test", ...tests.map((test) => `./${test}`), "--reporter=junit", `--reporter-outfile=${out}`],
    // A file Bun transpiled once outside `bun test` is cached without the globals
    // of its test runner: the cache is not asked.
    { BUN_RUNTIME_TRANSPILER_CACHE_PATH: "0" },
  )
  const results = new Set()
  const suites = []
  const xml = existsSync(out) ? readFileSync(out, "utf8") : ""
  for (const [, closing, kind, attributes, ending] of xml.matchAll(
    /<(\/?)(testsuite|testcase|failure|error|skipped)\b([^>]*?)(\/?)>/gv,
  )) {
    const attribute = (name) => unescaped(new RegExp(` ${name}="([^"]*)"`, "v").exec(attributes)?.[1] ?? "")
    if (kind === "testsuite") {
      if (closing === "/") {
        suites.pop()
      } else {
        suites.push(attribute("name"))
      }
    } else if (kind === "testcase" && closing !== "/") {
      const name = [...suites.slice(1), attribute("name")].join(" ")
      suites.case = `${suites[0]} :: ${name}`
      suites.status = "passed"
      if (ending === "/") {
        results.add(`${suites.case} :: passed`)
      }
    } else if (kind === "testcase") {
      results.add(`${suites.case} :: ${suites.status}`)
    } else {
      suites.status = kind === "skipped" ? "skipped" : "failed"
    }
  }
  // A file Bun could not load has no case: Bun says so where it prints.
  const printed = `${ran.stdout}${ran.stderr}`
  for (const test of tests) {
    const about = printed.split(`\n${test}:\n`)[1]?.split(/\n\S+\.test\.js:\n/v)[0] ?? ""
    const hasCase = [...results].some((result) => result.startsWith(`${test} :: `))
    if (!hasCase && about.includes("error")) {
      results.add(`${test} :: could not be loaded`)
    }
  }
  return results
}

// The pass/fail set: a test that was skipped neither passed nor failed, and the
// runners do not agree on which skipped tests to tell (Bun tells none of a file
// that has an `only`).
const judged = (results) => new Set([...results].filter((result) => !result.endsWith(" :: skipped")))

// What one set has that the other has not, both ways.
const differences = (name, ours, theirs) => [
  ...[...ours].filter((result) => !theirs.has(result)).map((result) => `sjs test only: ${result}`),
  ...[...theirs].filter((result) => !ours.has(result)).map((result) => `${name} only: ${result}`),
]

let status = 0
try {
  const ours = judged(underSjs())
  const others = { Jest: judged(underJest()), Vitest: judged(underVitest()), Bun: judged(underBun()) }
  console.log(`${tests.length} test files, ${ours.size} results under sjs test`)
  console.log(`${rejected.length} conformance fixtures set aside: the checker rejects their programs`)
  for (const [name, theirs] of Object.entries(others)) {
    const found = differences(name, ours, theirs)
    console.log(`${name}: ${theirs.size} results, ${found.length} differences`)
    for (const line of found) {
      console.log(`  ${line}`)
    }
    status = found.length === 0 ? status : 1
    if (!theirs.has(`${PROOF} :: failed`)) {
      console.log(`  ${name} did not fail the test that fails on purpose`)
      status = 1
    }
    // The comparison sees a runner that disagrees: here, one made to.
    const disagreeing = new Set([...theirs].map((result) => result.replace(`${PROOF} :: failed`, `${PROOF} :: passed`)))
    if (differences(name, ours, disagreeing).length !== 2) {
      console.log(`  the comparison did not see ${name} made to disagree`)
      status = 1
    }
  }
  console.log(status === 0 ? "the four runners agree" : "the runners do not agree")
} catch (error) {
  console.log(String(error?.message ?? error))
  status = 1
} finally {
  rmSync(work, { recursive: true, force: true })
}
process.exit(status)
