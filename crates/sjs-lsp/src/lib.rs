//! The language server (`sjs lsp`, SPEC.md §13.9, STORIES.md US-162): the Language
//! Server Protocol over a stream of framed JSON-RPC messages.
//!
//! - [`wire`]: the framing (`Content-Length`), and an inbox of the messages a
//!   client sends, read on a thread of its own so that the server sees what
//!   arrived while it was at work.
//! - [`uri`]: `file:` URIs and the paths they name.
//! - [`text`]: places in a text as the protocol counts them.
//! - [`server`]: the server: its life (`initialize`, `shutdown`, `exit`), the
//!   documents the editor holds open, the findings of the program published as
//!   diagnostics, each style finding's replacement offered as a code action, and
//!   the canonical layout of a document as an edit when the editor asks for it.
//!
//! What the findings of a program are is not decided here: the server is given a
//! [`Workspace`], which checks the program with the open documents as the editor
//! has them.

pub mod server;
pub mod text;
pub mod uri;
pub mod wire;

pub use server::{serve, Checked, Hover, Location, Signature, Symbol, Workspace};
pub use wire::{read_message, write_message, Inbox, Piped};
