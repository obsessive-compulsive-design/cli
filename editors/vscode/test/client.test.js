// The client against the real server: `node --test test/client.test.js`, after
// `cargo build -p sjs-cli`. `SJS` names another binary to run.

'use strict'

const assert = require('node:assert/strict')
const fs = require('node:fs')
const os = require('node:os')
const path = require('node:path')
const { test } = require('node:test')
const { pathToFileURL } = require('node:url')
const { Client, frame, framed } = require('../client.js')

const SJS = process.env.SJS ?? path.resolve(__dirname, '../../../target/debug/sjs')

const INDEX =
  'import { next } from "./next.js"\n\n/**\n * The total.\n *\n * @returns One more than one.\n */\nexport const total = () => next(1) ;\n'
const NEXT =
  '/**\n * One more.\n *\n * @param value A number.\n * @returns The next.\n */\nexport const next = (value) => value + 1\n'

/** A project on disk, and a client of a server started in it. */
function project(t) {
  const root = fs.realpathSync(fs.mkdtempSync(path.join(os.tmpdir(), 'sjs-vscode-')))
  fs.mkdirSync(path.join(root, 'src'))
  fs.writeFileSync(path.join(root, 'src/index.js'), INDEX)
  fs.writeFileSync(path.join(root, 'src/next.js'), NEXT)
  const published = new Map()
  const waiting = []
  const client = new Client({
    command: SJS,
    args: ['lsp'],
    cwd: root,
    onNotification: (method, params) => {
      if (method === 'textDocument/publishDiagnostics') {
        published.set(params.uri, params.diagnostics)
        waiting.splice(0).forEach((resolve) => resolve())
      }
    },
  })
  t.after(async () => {
    await client.stop()
    fs.rmSync(root, { recursive: true, force: true })
  })
  const uri = (name) => pathToFileURL(path.join(root, name)).toString()
  /** What is published of a file, once something is. */
  const findings = async (name) => {
    while (!published.has(uri(name))) {
      await new Promise((resolve) => waiting.push(resolve))
    }
    return published.get(uri(name))
  }
  return { root, client, uri, findings }
}

test('messages are framed by their length in bytes, however they arrive', () => {
  const first = frame({ text: 'é𝄞' })
  const second = frame({ n: 2 })
  assert.match(first.toString('utf8'), /^Content-Length: 17\r\n\r\n\{/)
  const both = Buffer.concat([first, second])
  assert.deepEqual(framed(both).bodies.map(JSON.parse), [{ text: 'é𝄞' }, { n: 2 }])
  assert.equal(framed(both).rest.length, 0)
  // A message that has not all arrived is left for when it has.
  for (let cut = 0; cut < first.length; cut += 1) {
    const part = framed(first.subarray(0, cut))
    assert.deepEqual(part.bodies, [])
    assert.equal(part.rest.length, cut)
  }
  assert.throws(() => framed(Buffer.from('Content-Type: x\r\n\r\n{}')), /Content-Length/)
})

test('the server is initialized, publishes what it finds, and formats a document', async (t) => {
  const { client, uri, findings, root } = project(t)
  client.start()
  const hello = await client.request('initialize', { rootUri: pathToFileURL(root).toString() })
  assert.equal(hello.capabilities.documentFormattingProvider, true)
  assert.equal(hello.capabilities.codeActionProvider, true)
  client.notify('initialized', {})
  const textDocument = { uri: uri('src/index.js'), languageId: 'javascript', version: 1, text: INDEX }
  client.notify('textDocument/didOpen', { textDocument })
  const found = await findings('src/index.js')
  assert.deepEqual(
    found.map((each) => `${each.code} ${each.range.start.line}:${each.range.start.character}`),
    ['S002 7:35'],
  )

  const range = { start: { line: 7, character: 0 }, end: { line: 7, character: 99 } }
  const actions = await client.request('textDocument/codeAction', {
    textDocument: { uri: uri('src/index.js') },
    range,
    context: { diagnostics: [] },
  })
  assert.equal(actions.length, 1)
  assert.equal(actions[0].kind, 'quickfix')

  const edits = await client.request('textDocument/formatting', {
    textDocument: { uri: uri('src/index.js') },
    options: { tabSize: 2, insertSpaces: true },
  })
  assert.equal(edits.length, 1)
  assert.equal(edits[0].newText, INDEX.replace(' ;', ''))
  assert.deepEqual(edits[0].range, {
    start: { line: 0, character: 0 },
    end: { line: 8, character: 0 },
  })

  const hover = await client.request('textDocument/hover', {
    textDocument: { uri: uri('src/index.js') },
    position: { line: 7, character: 28 },
  })
  assert.match(hover.contents.value, /next/)

  await assert.rejects(client.request('workspace/unheardOf', {}), /is not served/)

  const how = await client.stop()
  assert.equal(how.code, 0, 'shutdown and exit are a clean end')
  await assert.rejects(client.request('shutdown', null), /gone/)
})

test('a program that cannot be run, and a server that is killed, are told', async () => {
  const missing = new Client({ command: path.join(os.tmpdir(), 'no-such-sjs'), args: [], cwd: os.tmpdir(), onNotification: () => {} })
  missing.start()
  const asked = missing.request('initialize', {})
  asked.catch(() => {})
  const never = await missing.exited
  assert.equal(never.error.code, 'ENOENT')
  await assert.rejects(asked, /gone/)

  // A server that answers nothing is killed when it is stopped.
  const deaf = new Client({ command: 'sleep', args: ['60'], cwd: os.tmpdir(), onNotification: () => {} })
  deaf.start()
  const how = await deaf.stop(100)
  assert.equal(how.signal, 'SIGTERM')
})
