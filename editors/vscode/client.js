// A Language Server Protocol client over the standard streams of a process: the
// framing (`Content-Length`), requests that are answered, and notifications.
// Nothing here knows of VS Code, so it runs, and is tested, under plain node.

'use strict'

const { spawn } = require('node:child_process')

const SEPARATOR = Buffer.from('\r\n\r\n')

/**
 * Takes the whole messages off the front of what has arrived.
 *
 * @param {Buffer} arrived What has arrived and is not read yet.
 * @returns {{ bodies: string[], rest: Buffer }} The bodies of the messages that
 *   are whole, and what is left of a message that is not.
 */
function framed(arrived) {
  const bodies = []
  let rest = arrived
  for (;;) {
    const end = rest.indexOf(SEPARATOR)
    if (end < 0) {
      break
    }
    const header = rest.subarray(0, end).toString('ascii')
    const length = /content-length: *(\d+)/i.exec(header)
    if (length === null) {
      throw new Error(`a message without a Content-Length: ${header}`)
    }
    const from = end + SEPARATOR.length
    const to = from + Number(length[1])
    if (rest.length < to) {
      break
    }
    bodies.push(rest.subarray(from, to).toString('utf8'))
    rest = rest.subarray(to)
  }
  return { bodies, rest }
}

/**
 * A message as it is written to the server.
 *
 * @param {object} message The message.
 * @returns {Buffer} Its header and its body.
 */
function frame(message) {
  const body = Buffer.from(JSON.stringify(message), 'utf8')
  const header = Buffer.from(`Content-Length: ${body.length}\r\n\r\n`, 'ascii')
  return Buffer.concat([header, body])
}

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
    child.stdout.on('data', (chunk) => this.read(chunk))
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

  read(chunk) {
    let bodies = []
    try {
      const taken = framed(Buffer.concat([this.arrived, chunk]))
      bodies = taken.bodies
      this.arrived = taken.rest
    } catch (error) {
      this.onLog(`${error.message}\n`)
      this.arrived = Buffer.alloc(0)
    }
    for (const body of bodies) {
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
    if (this.process !== null) {
      this.process.stdin.write(frame(message))
    }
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

module.exports = { Client, framed, frame }
