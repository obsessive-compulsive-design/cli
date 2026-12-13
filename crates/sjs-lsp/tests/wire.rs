//! STORIES.md US-162: the framing of the protocol's messages, the inbox that reads
//! them on a thread of its own, `file:` URIs, and places as the protocol counts
//! them.

use sjs_diag::Json;
use sjs_lsp::text::{offset, position};
use sjs_lsp::uri::{path_of, uri_of};
use sjs_lsp::{read_message, write_message, Inbox, Piped};
use std::io::{self, Cursor, Read};
use std::path::{Path, PathBuf};

fn read_all(input: &str) -> (Vec<String>, Option<String>) {
    let mut input = Cursor::new(input.as_bytes().to_vec());
    let mut bodies = Vec::new();
    loop {
        match read_message(&mut input) {
            Ok(Some(body)) => bodies.push(body),
            Ok(None) => return (bodies, None),
            Err(error) => return (bodies, Some(error.to_string())),
        }
    }
}

#[test]
fn a_message_is_a_header_that_counts_the_bytes_of_its_body() {
    let (bodies, error) = read_all("Content-Length: 2\r\n\r\n{}Content-Length: 4\r\n\r\nnull");
    assert_eq!(
        (bodies, error),
        (vec!["{}".to_owned(), "null".to_owned()], None)
    );
    // Any case, other headers, and a body that is counted in bytes, not characters.
    let (bodies, error) = read_all(
        "Content-Type: application/vscode-jsonrpc; charset=utf-8\r\ncontent-length:  4 \r\nX\r\n\r\n\"é\"",
    );
    assert_eq!((bodies, error), (vec!["\"é\"".to_owned()], None));
    // Line ends without a carriage return are taken too.
    let (bodies, error) = read_all("Content-Length: 1\n\n7");
    assert_eq!((bodies, error), (vec!["7".to_owned()], None));
    assert_eq!(read_all(""), (Vec::new(), None), "no message is no error");
}

#[test]
fn what_is_no_message_is_an_error_that_says_why() {
    let error = |input: &str| read_all(input).1.expect("an error");
    assert_eq!(
        error("Content-Length: 2\r\n"),
        "the input ended inside the header of a message"
    );
    assert_eq!(error("\r\n{}"), "a message without `Content-Length`");
    assert_eq!(
        error("Content-Length: two\r\n\r\n{}"),
        "a `Content-Length` that is no count"
    );
    assert_eq!(
        error("Content-Length: -1\r\n\r\n{}"),
        "a `Content-Length` that is no count"
    );
    assert!(
        error("Content-Length: 5\r\n\r\n{}").contains("fill"),
        "a body cut short"
    );
    let mut bytes = b"Content-Length: 1\r\n\r\n".to_vec();
    bytes.push(0xFF);
    let mut input = Cursor::new(bytes);
    let failed = read_message(&mut input).expect_err("not text");
    assert_eq!(failed.to_string(), "a message that is not UTF-8");
    assert_eq!(failed.kind(), io::ErrorKind::InvalidData);
    // The first message is read before the second fails.
    let (bodies, failed) = read_all("Content-Length: 1\r\n\r\n1Content-Length: x\r\n\r\n");
    assert_eq!(bodies, ["1"]);
    assert!(failed.is_some());
}

#[test]
fn a_message_is_written_with_the_count_of_its_bytes_and_read_back() {
    let message = Json::map(vec![("text", Json::text("é")), ("id", Json::Int(1))]);
    let mut out = Vec::new();
    write_message(&mut out, &message).expect("written");
    let written = String::from_utf8(out).expect("text");
    let body = message.write();
    assert_eq!(
        written,
        format!("Content-Length: {}\r\n\r\n{body}", body.len())
    );
    assert_ne!(body.len(), body.chars().count(), "bytes, not characters");
    let (bodies, error) = read_all(&written.repeat(2));
    assert_eq!(error, None);
    assert_eq!(bodies, [body.clone(), body.clone()]);
    assert_eq!(Json::read(&bodies[0]), Ok(message));
}

/// A reader that fails when it is read.
struct Broken;

impl Read for Broken {
    fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
        Err(io::Error::other("the pipe broke"))
    }
}

#[test]
fn an_inbox_gives_the_messages_of_a_stream_in_order_and_then_nothing() {
    let framed = |body: &str| format!("Content-Length: {}\r\n\r\n{body}", body.len());
    let stream = [framed("1"), framed("2"), framed("3")].concat();
    let mut inbox = Piped::new(Box::new(Cursor::new(stream.into_bytes())));
    assert_eq!(inbox.next().expect("read"), Some("1".to_owned()));
    // What has arrived is there without waiting, once the thread has read it.
    let mut arrived = Vec::new();
    for _ in 0..5000 {
        arrived.extend(inbox.arrived().expect("read"));
        if arrived.len() == 2 {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    assert_eq!(arrived, ["2", "3"]);
    assert_eq!(inbox.next().expect("the end"), None);
    assert_eq!(inbox.next().expect("still the end"), None);
    assert_eq!(inbox.arrived().expect("still the end"), None);

    let mut empty = Piped::new(Box::new(io::empty()));
    assert_eq!(empty.next().expect("the end"), None);

    // What is no message is the error it is, and nothing follows it.
    let mut wrong = Piped::new(Box::new(Cursor::new(b"\r\n".to_vec())));
    let failed = wrong.next().expect_err("no message");
    assert_eq!(failed.to_string(), "a message without `Content-Length`");
    assert_eq!(wrong.next().expect("nothing more"), None);
    let mut broken = Piped::new(Box::new(Broken));
    assert_eq!(
        broken.next().expect_err("unread").to_string(),
        "the pipe broke"
    );
    let mut later = Piped::new(Box::new(Cursor::new(
        format!("{}x", framed("1")).into_bytes(),
    )));
    assert_eq!(later.next().expect("read"), Some("1".to_owned()));
    let mut failed = Ok(None);
    for _ in 0..5000 {
        failed = later.arrived();
        if failed.is_err() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    assert!(
        failed.is_err(),
        "an error that arrived is given without waiting"
    );
}

#[test]
fn a_file_uri_names_a_path_and_a_path_has_one_uri() {
    assert_eq!(path_of("file:///a/b.js"), Some(PathBuf::from("/a/b.js")));
    assert_eq!(
        path_of("file://localhost/a/b.js"),
        Some(PathBuf::from("/a/b.js"))
    );
    assert_eq!(
        path_of("file:///a%20b/%C3%A9%2f.js"),
        Some(PathBuf::from("/a b/é/.js")),
        "escapes are bytes of UTF-8, in either case"
    );
    assert_eq!(path_of("file:///100%25"), Some(PathBuf::from("/100%")));
    for no_path in [
        "https://example.com/a.js",
        "file://elsewhere/a.js",
        "file:a.js",
        "/a/b.js",
        "file:///a%",
        "file:///a%2",
        "file:///a%zz",
        "file:///a%FF",
    ] {
        assert_eq!(path_of(no_path), None, "{no_path}");
    }
    assert_eq!(
        uri_of(Path::new("/a/b-c_d.e~f/G9.js")),
        "file:///a/b-c_d.e~f/G9.js"
    );
    assert_eq!(
        uri_of(Path::new("/a b/é%.js")),
        "file:///a%20b/%C3%A9%25.js"
    );
    for path in ["/a b/é%.js", "/x/y.js", "/"] {
        assert_eq!(path_of(&uri_of(Path::new(path))), Some(PathBuf::from(path)));
    }
}

#[test]
fn a_place_is_a_line_from_zero_and_the_utf16_units_before_it() {
    let text = "ab\ncé𝄞d\n\nlast";
    assert_eq!(position(text, 0), (0, 0));
    assert_eq!(
        position(text, 2),
        (0, 2),
        "the end of a line is on the line"
    );
    assert_eq!(position(text, 3), (1, 0));
    assert_eq!(position(text, 4), (1, 1));
    assert_eq!(position(text, 6), (1, 2), "`é` is two bytes and one unit");
    assert_eq!(
        position(text, 10),
        (1, 4),
        "`𝄞` is four bytes and two units"
    );
    assert_eq!(position(text, 12), (2, 0));
    assert_eq!(position(text, 13), (3, 0));
    assert_eq!(position(text, text.len()), (3, 4));
    assert_eq!(position(text, 999), (3, 4), "past the end is the end");
    assert_eq!(position(text, 5), (3, 4), "inside a character is the end");
    assert_eq!(position("", 0), (0, 0));
}

#[test]
fn a_message_that_cannot_be_written_is_the_error_of_the_output() {
    struct Closed;
    impl io::Write for Closed {
        fn write(&mut self, _: &[u8]) -> io::Result<usize> {
            Err(io::Error::other("closed"))
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }
    let failed = write_message(&mut Closed, &Json::Null).expect_err("closed");
    assert_eq!(failed.to_string(), "closed");
}

#[test]
fn a_line_and_a_character_are_a_byte_of_the_text() {
    let text = "ab\ncé𝄞d\n\nlast";
    for at in [0, 1, 2, 3, 4, 6, 10, 11, 12, 13, 15, text.len()] {
        assert_eq!(offset(text, position(text, at)), at, "{at}");
    }
    assert_eq!(
        offset(text, (0, 99)),
        2,
        "past the end of a line is its end"
    );
    assert_eq!(
        offset(text, (1, 3)),
        10,
        "inside a pair of units is after the pair"
    );
    assert_eq!(offset(text, (2, 5)), 12, "an empty line");
    assert_eq!(offset(text, (3, 99)), text.len());
    assert_eq!(
        offset(text, (4, 0)),
        text.len(),
        "past the last line is the end"
    );
    assert_eq!(offset(text, (99, 1)), text.len());
    assert_eq!(offset("", (0, 0)), 0);
    assert_eq!(offset("a\n", (1, 0)), 2);
}
