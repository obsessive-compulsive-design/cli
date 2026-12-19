// A Language Server Protocol client over the standard streams of a process:
// requests that are answered, and notifications. Nothing here knows of VS Code,
// so it runs, and is tested, under plain node. This is the host of the framing
// module: the process, its streams and the JSON are node's, and stay here.

'use strict'

const { spawn } = require('node:child_process')

// The framing of the protocol is a module of Strict JS (`framing/src/index.js`,
// checked and tested by `sjs`): it knows of bytes and text and nothing of node.
// It is an ES module and this file is not, so it is loaded when it is first
// needed, and what is written or read before then waits for it.
const framing = import('./framing/src/index.js')

/** A server process and the conversation with it. */
class Client {
  /**
   * @param {object} options
   * @param {string} options.command The program to run.
   * @param {string[]} options.args Its arguments.
   * @param {string} options.cwd Where it runs.
   * @param {(method: string, params: any) => void} options.onNotification Called
   *   with each notification of the server.
   * @param {(text: string) => void} [options.onLog] Called with what the server
   *   writes to its standard error, and with what goes wrong here.
   */
  constructor({ command, args, cwd, onNotification, onLog }) {
    this.command = command
    this.args = args
    this.cwd = cwd
    this.onNotification = onNotification
    this.onLog = onLog ?? (() => {})
    this.process = null
    this.arrived = Buffer.alloc(0)
    this.next = 1
    /** @type {Map<number, { resolve: Function, reject: Function }>} */
    this.waiting = new Map()
    /** Settled when the process is gone: with its exit code, or with why it never ran. */
    this.exited = new Promise((resolve) => {
      this.gone = resolve
    })
  }

  /** Starts the process. `exited` says how it ended, or that it never started. */
  start() {
    const child = spawn(this.command, this.args, {
      cwd: this.cwd,
      stdio: ['pipe', 'pipe', 'pipe'],
    })
    this.process = child
    framing.then(({ framed }) => child.stdout.on('data', (chunk) => this.read(framed, chunk)))
    child.stderr.on('data', (chunk) => this.onLog(chunk.toString('utf8')))
    // A pipe that closes is known by the exit: writing to it is no other failure.
    child.stdin.on('error', () => {})
    child.on('error', (error) => this.end({ error }))
    child.on('exit', (code, signal) => this.end({ code, signal }))
  }

  /** The process is gone: nothing that waits will be answered. */
  end(how) {
    if (this.process === null) {
      return
    }
    this.process = null
    for (const { reject } of this.waiting.values()) {
      reject(new Error('the server is gone'))
    }
    this.waiting.clear()
    this.gone(how)
  }

  read(framed, chunk) {
    const taken = framed(Buffer.concat([this.arrived, chunk]))
    this.arrived = taken.rest
    if (taken.broken) {
      // Nothing after a header without a length can be told apart.
      this.onLog('a message without a Content-Length: what arrived is dropped\n')
      this.arrived = Buffer.alloc(0)
    }
    for (const body of taken.bodies) {
      let message
      try {
        message = JSON.parse(body)
      } catch (error) {
        this.onLog(`a message that is not JSON: ${error.message}\n`)
        continue
      }
      this.take(message)
    }
  }

  take(message) {
    if (typeof message.method === 'string') {
      if (message.id === undefined) {
        this.onNotification(message.method, message.params)
      } else {
        // The server asks nothing this client answers.
        const error = { code: -32601, message: `\`${message.method}\` is not served` }
        this.write({ jsonrpc: '2.0', id: message.id, error })
      }
      return
    }
    const asked = this.waiting.get(message.id)
    if (asked === undefined) {
      return
    }
    this.waiting.delete(message.id)
    if (message.error) {
      asked.reject(new Error(message.error.message))
    } else {
      asked.resolve(message.result)
    }
  }

  write(message) {
    const body = JSON.stringify(message)
    // In the order they were written: each waits for the module, as the first did.
    framing.then(({ frame }) => {
      if (this.process !== null) {
        this.process.stdin.write(frame(body))
      }
    })
  }

  /**
   * Asks the server something.
   *
   * @param {string} method
   * @param {any} params
   * @returns {Promise<any>} What it answers: rejected when it refuses, or is gone.
   */
  request(method, params) {
    if (this.process === null) {
      return Promise.reject(new Error('the server is gone'))
    }
    const id = this.next
    this.next += 1
    const answered = new Promise((resolve, reject) => {
      this.waiting.set(id, { resolve, reject })
    })
    this.write({ jsonrpc: '2.0', id, method, params })
    return answered
  }

  /**
   * Tells the server something.
   *
   * @param {string} method
   * @param {any} params
   */
  notify(method, params) {
    this.write({ jsonrpc: '2.0', method, params })
  }

  /**
   * Ends the conversation as the protocol has it, `shutdown` then `exit`, and
   * kills the process when it has not left within `patience` milliseconds.
   *
   * @param {number} [patience]
   * @returns {Promise<object>} How the process ended.
   */
  async stop(patience = 2000) {
    const child = this.process
    if (child === null) {
      return this.exited
    }
    const timer = setTimeout(() => child.kill(), patience)
    try {
      await this.request('shutdown', null)
      this.notify('exit', null)
    } catch {
      child.kill()
    }
    const how = await this.exited
    clearTimeout(timer)
    return how
  }
}

module.exports = { Client }
