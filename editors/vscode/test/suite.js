// The extension inside VS Code: run by `test/vscode.sh`, which starts an editor
// of its own on a copy of `test/fixture` and hands it this file.

'use strict'

const assert = require('node:assert/strict')
const fs = require('node:fs')
const vscode = require('vscode')

/** Waits for `look` to return something, a few seconds at most. */
async function until(what, look) {
  for (let tries = 0; tries < 300; tries += 1) {
    const seen = await look()
    if (seen) {
      return seen
    }
    await new Promise((resolve) => setTimeout(resolve, 100))
  }
  throw new Error(`timed out waiting for ${what}`)
}

function ours(uri) {
  return vscode.languages.getDiagnostics(uri).filter((found) => found.source === 'sjs')
}

let step = 'opening the document'

async function suite() {
  // A command is asked again when it is cancelled: the editor's own JavaScript
  // support cancels what it is asked while it starts.
  const run = async (command, ...list) => {
    const done = await until(command, () =>
      vscode.commands.executeCommand(command, ...list).then(
        (value) => ({ value }),
        () => null,
      ),
    )
    return done.value
  }
  const folder = vscode.workspace.workspaceFolders[0].uri
  const index = vscode.Uri.joinPath(folder, 'src/index.js')
  const document = await vscode.workspace.openTextDocument(index)
  // While the window is still starting, showing a document may be cancelled.
  const editor = await until('the editor', () =>
    vscode.window.showTextDocument(document).then(
      (shown) => shown,
      () => null,
    ),
  )
  const before = document.getText()

  // What `sjs lint` finds is shown.
  step = 'findings'
  const found = await until('the findings', () => (ours(index).length > 0 ? ours(index) : null))
  assert.deepEqual(
    found.map((each) => `${each.code} ${each.range.start.line}:${each.range.start.character}`),
    ['S002 7:35'],
  )
  assert.equal(found[0].severity, vscode.DiagnosticSeverity.Warning)

  // The style finding is a quick fix.
  step = 'quick fix'
  const kind = vscode.CodeActionKind.QuickFix.value
  const actions = await run('vscode.executeCodeActionProvider', index, found[0].range, kind)
  const fix = actions.find((action) => action.title.startsWith('S002'))
  assert.ok(fix, `a quick fix for S002 among ${actions.map((action) => action.title)}`)
  assert.equal(fix.edit.entries()[0][1][0].newText, '')

  // Hover, signature help, definition, references and symbols.
  step = 'hover and navigation'
  const onNext = new vscode.Position(7, 28)
  const hovers = await run('vscode.executeHoverProvider', index, onNext)
  const shown = hovers.flatMap((hover) => hover.contents.map((part) => part.value ?? part))
  assert.ok(
    shown.some((text) => text.startsWith('```\nnext')),
    `the type of \`next\` among ${JSON.stringify(shown)}`,
  )
  const inCall = new vscode.Position(7, 32)
  const help = await run('vscode.executeSignatureHelpProvider', index, inCall, '(')
  assert.match(help.signatures[0].label, /next/)
  const places = await run('vscode.executeDefinitionProvider', index, onNext)
  const paths = places.map((place) => (place.uri ?? place.targetUri).path)
  assert.ok(
    paths.some((path) => path.endsWith('/src/next.js')),
    `next.js among ${paths}`,
  )
  const uses = await run('vscode.executeReferenceProvider', index, onNext)
  assert.ok(uses.some((use) => use.uri.path.endsWith('/src/index.js')))
  const symbols = await run('vscode.executeDocumentSymbolProvider', index)
  assert.ok(symbols.some((symbol) => symbol.name === 'total'))
  const all = await run('vscode.executeWorkspaceSymbolProvider', 'next')
  assert.ok(all.some((symbol) => symbol.name === 'next'))

  // Formatting is the canonical layout, and what is found follows the text.
  step = 'formatting'
  await run('editor.action.formatDocument')
  await until('the layout', () => document.getText() !== before)
  assert.equal(document.getText(), before.replace(' ;', ''))
  await until('no finding', () => ours(index).length === 0)

  // And on save, when the editor is set to: the file on disk is the layout.
  step = 'formatting on save'
  const laid = document.getText()
  const end = document.lineAt(document.lineCount - 2).range.end
  await editor.edit((edit) => edit.insert(end, ' ;'))
  assert.equal(document.getText(), before)
  await document.save()
  await until('the layout on disk', () => fs.readFileSync(index.fsPath, 'utf8') === laid)
  assert.equal(document.getText(), laid)
  await until('no finding', () => ours(index).length === 0)
  await editor.edit((edit) => edit.insert(new vscode.Position(0, 0), 'const unused = 1 == 2\n'))
  const after = await until('the new findings', () => (ours(index).length > 0 ? ours(index) : null))
  assert.ok(after.some((each) => each.code === 'E000' && each.range.start.line === 0))
  assert.equal(after[0].severity, vscode.DiagnosticSeverity.Error)
  // A file with a syntax error is not laid out.
  step = 'formatting a file with a syntax error'
  const unsafe = document.getText()
  await run('editor.action.formatDocument')
  await new Promise((resolve) => setTimeout(resolve, 500))
  assert.equal(document.getText(), unsafe)

  // The server is started again when asked, and findings come back.
  step = 'restarting'
  await run('sjs.restartServer')
  await until('the findings again', () => ours(index).length > 0)
  await run('workbench.action.revertAndCloseActiveEditor')
}

exports.run = async () => {
  const report = process.env.SJS_TEST_REPORT
  try {
    await suite()
    if (report) {
      fs.writeFileSync(report, 'passed\n')
    }
  } catch (error) {
    if (report) {
      fs.writeFileSync(report, `failed at: ${step}\n${error.stack}\n`)
    }
    throw error
  }
}
