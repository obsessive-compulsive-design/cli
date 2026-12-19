// The sjs extension: runs `sjs lsp` for each workspace folder that has a
// JavaScript file open, tells it what the editor does with its documents, shows
// what it finds, and asks it what the editor is asked (quick fixes, formatting,
// hover, signature help, definitions, references and symbols).
//
// It has no dependency: the protocol client is `client.js`, and the rest is the
// VS Code API.

'use strict'

const fs = require('node:fs')
const os = require('node:os')
const path = require('node:path')
const vscode = require('vscode')
const { Client } = require('./client.js')

const SELECTOR = { language: 'javascript', scheme: 'file' }
/** A server that ends this many times within `CRASH_WINDOW` is not started again. */
const CRASH_LIMIT = 3
const CRASH_WINDOW = 60_000

/** @type {vscode.OutputChannel} */
let output
/** @type {vscode.DiagnosticCollection} */
let diagnostics
/** The servers at work, by the URI of their workspace folder ('' for no folder). */
const sessions = new Map()
/** When the server of each folder ended on its own, lately. */
const crashes = new Map()
/** Folders whose server ended too often: not started again until asked. */
const givenUp = new Set()
let notFoundShown = false

// ---------------------------------------------------------------- settings

function settings(scope) {
  return vscode.workspace.getConfiguration('sjs', scope)
}

/** Whether `name` is a program on the PATH. */
function onPath(name) {
  const names = process.platform === 'win32' ? [`${name}.exe`, name] : [name]
  const dirs = (process.env.PATH ?? '').split(path.delimiter).filter(Boolean)
  return dirs.some((dir) => names.some((each) => fs.existsSync(path.join(dir, each))))
}

/** The program to run for a folder: the `sjs.path` setting, made a path. */
function commandFor(folder) {
  let configured = String(settings(folder?.uri).get('path') ?? '').trim() || 'sjs'
  if (configured === 'sjs') {
    // An editor that was not started from a shell may not have cargo's
    // directory on its PATH.
    const name = process.platform === 'win32' ? 'sjs.exe' : 'sjs'
    const installed = path.join(os.homedir(), '.cargo', 'bin', name)
    return !onPath('sjs') && fs.existsSync(installed) ? installed : configured
  }
  if (configured === '~' || configured.startsWith('~/')) {
    configured = path.join(os.homedir(), configured.slice(1))
  }
  if (folder !== undefined) {
    configured = configured.replaceAll('${workspaceFolder}', folder.uri.fsPath)
    if (!path.isAbsolute(configured) && /[\\/]/.test(configured)) {
      configured = path.resolve(folder.uri.fsPath, configured)
    }
  }
  return configured
}

/** Whether a document is one the server is told of. */
function served(document) {
  return (
    document.languageId === 'javascript' &&
    document.uri.scheme === 'file' &&
    settings(document.uri).get('enable') !== false
  )
}

// ------------------------------------------------------------ conversions

function toRange(range) {
  return new vscode.Range(
    range.start.line,
    range.start.character,
    range.end.line,
    range.end.character,
  )
}

function fromPosition(position) {
  return { line: position.line, character: position.character }
}

function fromRange(range) {
  return { start: fromPosition(range.start), end: fromPosition(range.end) }
}

function toLocation(location) {
  return new vscode.Location(vscode.Uri.parse(location.uri), toRange(location.range))
}

function toDiagnostic(found) {
  const severity =
    found.severity === 1 ? vscode.DiagnosticSeverity.Error : vscode.DiagnosticSeverity.Warning
  const shown = new vscode.Diagnostic(toRange(found.range), found.message, severity)
  shown.code = found.code
  shown.source = found.source
  shown.relatedInformation = (found.relatedInformation ?? []).map(
    (related) =>
      new vscode.DiagnosticRelatedInformation(toLocation(related.location), related.message),
  )
  return shown
}

function toMarkdown(said) {
  return said?.value ? new vscode.MarkdownString(said.value) : undefined
}

function toSymbol(symbol) {
  // The protocol numbers the kinds from 1, and VS Code from 0.
  return new vscode.SymbolInformation(
    symbol.name,
    symbol.kind - 1,
    symbol.containerName ?? '',
    toLocation(symbol.location),
  )
}

// ---------------------------------------------------------------- sessions

/** The key of the session a document belongs to, and its workspace folder. */
function placeOf(document) {
  const folder = vscode.workspace.getWorkspaceFolder(document.uri)
  return { key: folder?.uri.toString() ?? '', folder }
}

function log(text) {
  output.append(text)
}

/** Starts the server of a folder: of the directory of `document`, for a document
 *  that is in no folder. */
function start(key, folder, document) {
  const command = commandFor(folder)
  const cwd = folder?.uri.fsPath ?? path.dirname(document.uri.fsPath)
  const session = {
    key,
    command,
    /** The documents the server holds open, by their URI. */
    open: new Set(),
    /** The files it published findings of, by their URI. */
    published: new Set(),
    /** Whether it is being stopped here: its end is no crash. */
    stopping: false,
    client: null,
    ready: null,
  }
  const client = new Client({
    command,
    args: ['lsp'],
    cwd,
    onLog: log,
    onNotification: (method, params) => notified(session, method, params),
  })
  session.client = client
  log(`[sjs] starting \`${command} lsp\` in ${cwd}\n`)
  client.start()
  const rootUri = folder?.uri.toString() ?? null
  const hello = client.request('initialize', {
    processId: process.pid,
    clientInfo: { name: 'sjs-vscode' },
    rootUri,
    workspaceFolders: folder ? [{ uri: rootUri, name: folder.name }] : null,
    capabilities: {},
  })
  session.ready = hello.then(
    () => {
      client.notify('initialized', {})
      return true
    },
    () => false,
  )
  client.exited.then((how) => ended(session, how))
  sessions.set(key, session)
  return session
}

/** What the server says without being asked. */
function notified(session, method, params) {
  if (method === 'textDocument/publishDiagnostics') {
    const uri = vscode.Uri.parse(params.uri)
    const found = params.diagnostics.map(toDiagnostic)
    diagnostics.set(uri, found)
    if (found.length > 0) {
      session.published.add(uri.toString())
    } else {
      session.published.delete(uri.toString())
    }
  } else if (method === 'window/showMessage') {
    log(`[sjs] ${params.message}\n`)
    vscode.window.showErrorMessage(`sjs: ${params.message}`)
  }
}

/** A server is gone: its findings go with it, and it is started again unless it
 *  was stopped here, cannot be found, or keeps ending. */
function ended(session, how) {
  if (sessions.get(session.key) === session) {
    sessions.delete(session.key)
  }
  if (session.stopping) {
    return
  }
  for (const uri of session.published) {
    diagnostics.delete(vscode.Uri.parse(uri))
  }
  if (how.error) {
    log(`[sjs] \`${session.command}\` could not be run: ${how.error.message}\n`)
    givenUp.add(session.key)
    if (!notFoundShown) {
      notFoundShown = true
      const said = `sjs: \`${session.command}\` could not be run. Install it with \`cargo install --git https://github.com/obsessive-compulsive-design/cli sjs-cli\`, or set "sjs.path".`
      vscode.window.showErrorMessage(said, 'Open Settings').then((chosen) => {
        if (chosen) {
          vscode.commands.executeCommand('workbench.action.openSettings', 'sjs.path')
        }
      })
    }
    return
  }
  log(`[sjs] the server ended (code ${how.code}, signal ${how.signal})\n`)
  const now = Date.now()
  const lately = (crashes.get(session.key) ?? []).filter((at) => now - at < CRASH_WINDOW)
  lately.push(now)
  crashes.set(session.key, lately)
  if (lately.length >= CRASH_LIMIT) {
    givenUp.add(session.key)
    const said = 'sjs: the language server keeps ending. See the sjs output for why.'
    vscode.window.showErrorMessage(said, 'Restart', 'Show Output').then((chosen) => {
      if (chosen === 'Restart') {
        restart()
      } else if (chosen === 'Show Output') {
        output.show()
      }
    })
    return
  }
  syncAll()
}

/** The session of a document, started when there is none: `null` for a document
 *  that is not served. */
function sessionFor(document) {
  if (!served(document)) {
    return null
  }
  const { key, folder } = placeOf(document)
  if (givenUp.has(key)) {
    return null
  }
  return sessions.get(key) ?? start(key, folder, document)
}

/** The session that holds a document open. */
function holding(document) {
  const session = sessions.get(placeOf(document).key)
  return session?.open.has(document.uri.toString()) ? session : null
}

// --------------------------------------------------------------- documents

function opened(document) {
  const session = sessionFor(document)
  const uri = document.uri.toString()
  if (session === null || session.open.has(uri)) {
    return
  }
  session.open.add(uri)
  const textDocument = {
    uri,
    languageId: document.languageId,
    version: document.version,
    text: document.getText(),
  }
  session.ready.then(() => session.client.notify('textDocument/didOpen', { textDocument }))
}

function changed(event) {
  const document = event.document
  const session = holding(document)
  // An event with no change is of the document's state, not of its text.
  if (session === null || event.contentChanges.length === 0) {
    return
  }
  const params = {
    textDocument: { uri: document.uri.toString(), version: document.version },
    // The whole text, each time: that is what the server takes.
    contentChanges: [{ text: document.getText() }],
  }
  session.ready.then(() => session.client.notify('textDocument/didChange', params))
}

function saved(document) {
  const session = holding(document)
  if (session !== null) {
    const params = { textDocument: { uri: document.uri.toString() } }
    session.ready.then(() => session.client.notify('textDocument/didSave', params))
  }
}

function closed(document) {
  const session = holding(document)
  if (session !== null) {
    const uri = document.uri.toString()
    session.open.delete(uri)
    session.ready.then(() =>
      session.client.notify('textDocument/didClose', { textDocument: { uri } }),
    )
  }
}

/** Tells the servers of every document the editor has open. */
function syncAll() {
  for (const document of vscode.workspace.textDocuments) {
    opened(document)
  }
}

/** Stops every server. Their findings are taken down, unless the editor is
 *  closing and has taken them down itself. */
async function stopAll(closing = false) {
  const stopped = []
  for (const session of sessions.values()) {
    session.stopping = true
    stopped.push(session.client.stop())
  }
  sessions.clear()
  await Promise.all(stopped)
  if (!closing) {
    diagnostics.clear()
  }
}

/** Stops every server and starts them again for what is open. */
async function restart() {
  await stopAll()
  crashes.clear()
  givenUp.clear()
  notFoundShown = false
  syncAll()
}

// ---------------------------------------------------------------- requests

/** Asks the server that holds a document open: `undefined` when none does, or
 *  when it does not answer. */
async function ask(document, method, params) {
  const session = holding(document)
  if (session === null || !(await session.ready)) {
    return undefined
  }
  const textDocument = { uri: document.uri.toString() }
  try {
    return await session.client.request(method, { textDocument, ...params })
  } catch (error) {
    log(`[sjs] ${method}: ${error.message}\n`)
    return undefined
  }
}

const provider = {
  async provideCodeActions(document, range, context) {
    const quickFix = vscode.CodeActionKind.QuickFix
    if (context.only && !context.only.contains(quickFix)) {
      return []
    }
    const params = { range: fromRange(range), context: { diagnostics: [] } }
    const actions = (await ask(document, 'textDocument/codeAction', params)) ?? []
    return actions.map((found) => {
      const action = new vscode.CodeAction(found.title, quickFix)
      action.edit = new vscode.WorkspaceEdit()
      for (const [uri, edits] of Object.entries(found.edit.changes)) {
        for (const edit of edits) {
          action.edit.replace(vscode.Uri.parse(uri), toRange(edit.range), edit.newText)
        }
      }
      // The findings of the editor that the action puts right.
      action.diagnostics = context.diagnostics.filter((shown) =>
        (found.diagnostics ?? []).some(
          (fixed) =>
            shown.source === 'sjs' &&
            String(shown.code) === String(fixed.code) &&
            shown.range.isEqual(toRange(fixed.range)),
        ),
      )
      return action
    })
  },

  async provideDocumentFormattingEdits(document) {
    const params = { options: { tabSize: 2, insertSpaces: true } }
    const edits = await ask(document, 'textDocument/formatting', params)
    if (edits === null) {
      // The server lays out nothing it cannot lay out safely.
      vscode.window.setStatusBarMessage(
        'sjs: not formatted, the file has a syntax error (E000 or E001)',
        5000,
      )
    }
    return (edits ?? []).map((edit) => vscode.TextEdit.replace(toRange(edit.range), edit.newText))
  },

  async provideHover(document, position) {
    const params = { position: fromPosition(position) }
    const shown = await ask(document, 'textDocument/hover', params)
    return shown
      ? new vscode.Hover(toMarkdown(shown.contents) ?? '', toRange(shown.range))
      : undefined
  },

  async provideSignatureHelp(document, position) {
    const params = { position: fromPosition(position) }
    const shown = await ask(document, 'textDocument/signatureHelp', params)
    if (!shown) {
      return undefined
    }
    const help = new vscode.SignatureHelp()
    help.signatures = shown.signatures.map((signature) => {
      const information = new vscode.SignatureInformation(
        signature.label,
        toMarkdown(signature.documentation),
      )
      information.parameters = (signature.parameters ?? []).map(
        (parameter) =>
          new vscode.ParameterInformation(parameter.label, toMarkdown(parameter.documentation)),
      )
      return information
    })
    help.activeSignature = shown.activeSignature ?? 0
    help.activeParameter = shown.activeParameter ?? 0
    return help
  },

  async provideDefinition(document, position) {
    const params = { position: fromPosition(position) }
    const found = (await ask(document, 'textDocument/definition', params)) ?? []
    return found.map(toLocation)
  },

  async provideReferences(document, position, context) {
    const params = {
      position: fromPosition(position),
      context: { includeDeclaration: context.includeDeclaration },
    }
    const found = (await ask(document, 'textDocument/references', params)) ?? []
    return found.map(toLocation)
  },

  async provideDocumentSymbols(document) {
    const found = (await ask(document, 'textDocument/documentSymbol', {})) ?? []
    return found.map(toSymbol)
  },

  async provideWorkspaceSymbols(query) {
    const asked = [...sessions.values()].map(async (session) => {
      if (!(await session.ready)) {
        return []
      }
      try {
        return (await session.client.request('workspace/symbol', { query })) ?? []
      } catch {
        return []
      }
    })
    const found = await Promise.all(asked)
    return found.flat().map(toSymbol)
  },
}

// --------------------------------------------------------------- lifecycle

function activate(context) {
  output = vscode.window.createOutputChannel('sjs')
  diagnostics = vscode.languages.createDiagnosticCollection('sjs')
  const languages = vscode.languages
  const kinds = { providedCodeActionKinds: [vscode.CodeActionKind.QuickFix] }
  context.subscriptions.push(
    output,
    diagnostics,
    vscode.workspace.onDidOpenTextDocument(opened),
    vscode.workspace.onDidChangeTextDocument(changed),
    vscode.workspace.onDidSaveTextDocument(saved),
    vscode.workspace.onDidCloseTextDocument(closed),
    vscode.workspace.onDidChangeConfiguration((event) => {
      if (event.affectsConfiguration('sjs')) {
        restart()
      }
    }),
    vscode.workspace.onDidChangeWorkspaceFolders(() => restart()),
    vscode.commands.registerCommand('sjs.restartServer', restart),
    vscode.commands.registerCommand('sjs.showOutput', () => output.show()),
    languages.registerCodeActionsProvider(SELECTOR, provider, kinds),
    languages.registerDocumentFormattingEditProvider(SELECTOR, provider),
    languages.registerHoverProvider(SELECTOR, provider),
    languages.registerSignatureHelpProvider(SELECTOR, provider, '(', ','),
    languages.registerDefinitionProvider(SELECTOR, provider),
    languages.registerReferenceProvider(SELECTOR, provider),
    languages.registerDocumentSymbolProvider(SELECTOR, provider),
    languages.registerWorkspaceSymbolProvider(provider),
  )
  syncAll()
}

function deactivate() {
  return stopAll(true)
}

module.exports = { activate, deactivate }
