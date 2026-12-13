//! JSON-RPC framing as the Language Server Protocol has it: each message is a
//! header of `Name: value` lines ended by an empty line, of which `Content-Length`
//! counts the bytes of the body that follows.

use sjs_diag::Json;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::sync::mpsc::{channel, Receiver};

fn invalid(what: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, what.to_owned())
}

/// The body of the next message of `input`: `None` when the input ends before a
/// message begins.
///
/// # Errors
///
/// The input cannot be read; it ends inside a message; the header has no
/// `Content-Length`, or one that is no count; the body is not UTF-8.
pub fn read_message(input: &mut dyn BufRead) -> io::Result<Option<String>> {
    let mut length = None;
    let mut begun = false;
    loop {
        let mut line = String::new();
        if input.read_line(&mut line)? == 0 {
            let ended = invalid("the input ended inside the header of a message");
            return if begun { Err(ended) } else { Ok(None) };
        }
        begun = true;
        let line = line.trim_end_matches(['\r', '\n']);
        if line.is_empty() {
            break;
        }
        let (name, value) = line.split_once(':').unwrap_or((line, ""));
        if name.eq_ignore_ascii_case("content-length") {
            let count = value.trim().parse::<usize>();
            length = Some(count.map_err(|_| invalid("a `Content-Length` that is no count"))?);
        }
    }
    let length = length.ok_or_else(|| invalid("a message without `Content-Length`"))?;
    let mut body = vec![0; length];
    input.read_exact(&mut body)?;
    let body = String::from_utf8(body);
    body.map(Some)
        .map_err(|_| invalid("a message that is not UTF-8"))
}

/// Writes a message, framed, and sends it on its way.
///
/// # Errors
///
/// The output cannot be written.
pub fn write_message(out: &mut dyn Write, message: &Json) -> io::Result<()> {
    let body = message.write();
    write!(out, "Content-Length: {}\r\n\r\n{body}", body.len())?;
    out.flush()
}

/// The messages a client sends, in order.
pub trait Inbox {
    /// The body of the next message, waited for: `None` when the client is gone.
    ///
    /// # Errors
    ///
    /// What the client sent is no message.
    fn next(&mut self) -> io::Result<Option<String>>;

    /// The body of the next message, if one has arrived already: no waiting.
    ///
    /// # Errors
    ///
    /// What the client sent is no message.
    fn arrived(&mut self) -> io::Result<Option<String>>;
}

/// The messages of a stream, read on a thread of their own: what arrives while
/// the server is at work is there when it looks.
pub struct Piped {
    messages: Receiver<io::Result<Option<String>>>,
}

impl Piped {
    /// Reads the messages of `input` from now on.
    #[must_use]
    pub fn new(input: Box<dyn Read + Send>) -> Self {
        let (sender, messages) = channel();
        std::thread::spawn(move || {
            let mut input = BufReader::new(input);
            loop {
                let read = read_message(&mut input);
                let more = matches!(read, Ok(Some(_)));
                // A server that is gone hears nothing: there is no one to tell.
                let _ = sender.send(read);
                if !more {
                    break;
                }
            }
        });
        Self { messages }
    }
}

impl Inbox for Piped {
    fn next(&mut self) -> io::Result<Option<String>> {
        // Nothing more is sent once the stream ended or failed.
        self.messages.recv().unwrap_or(Ok(None))
    }

    fn arrived(&mut self) -> io::Result<Option<String>> {
        self.messages.try_recv().unwrap_or(Ok(None))
    }
}
