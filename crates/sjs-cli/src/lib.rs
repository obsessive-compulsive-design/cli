//! The `sjs` command line (SPEC.md §13).
//!
//! US-005 ships dispatch: the eight commands are recognised case-sensitively, every
//! command honours `--help`, a malformed invocation is a usage error (exit 2) that prints
//! the command's help, and an I/O failure is an internal failure (exit 70). Commands other
//! than `help` are stubs that exit 70 until their own story lands. US-006 resolves the
//! root and validates every flag value before a command runs. US-049 lands `sjs format`, US-137 `sjs lint`, US-138 `sjs build`, US-150 to US-153 `sjs map`, US-154 and US-155 `sjs docs`, US-148 `sjs test`.

mod args;
mod build;
mod commands;
mod docs;
mod examples;
mod exit;
mod format;
mod lint;
pub mod lsp;
mod map;
mod navigate;
mod options;
pub mod pipeline;
pub mod report;
mod test;

use std::ffi::OsString;
use std::io::{self, Read, Write};
use std::path::Path;

pub use args::{parse, Invocation, UsageError};
pub use commands::{
    command_list, help_text, spec_section, usage_text, Command, FlagSpec, Takes, UnknownCommand,
};
pub use examples::run_examples;
pub use exit::{
    exit_code, Outcome, EXIT_COUNT_CAP, EXIT_ERRORS, EXIT_INTERNAL, EXIT_OK, EXIT_USAGE,
};
pub use options::{
    default_out, CommandOptions, DocsFormat, MapFormat, Options, OptionsError, Reporter,
};

/// Runs `sjs` with the arguments after the program name and returns the exit code.
///
/// Every failure is turned into an exit code here, so `main` has nothing to decide: a
/// write error on `stdout` or `stderr` is an internal failure (70).
///
/// The signature is deliberately monomorphic (`Vec`, `dyn Write`): a generic entry point
/// gets one instantiation per test and the coverage gate then demands every branch in
/// every instantiation.
pub fn run(args: Vec<OsString>, stdout: &mut dyn Write, stderr: &mut dyn Write) -> u8 {
    // An empty working directory means "relative to the process", which is what every
    // path here is anyway; there is no failure to report.
    let cwd = std::env::current_dir().unwrap_or_default();
    let input = Box::new(io::stdin());
    run_on(args, &cwd, &examples::environment(), input, stdout, stderr)
}

/// [`run`] with an explicit working directory, against which the default root, entries
/// and `--out` are resolved.
pub fn run_in(
    args: Vec<OsString>,
    cwd: &Path,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> u8 {
    run_in_env(args, cwd, &examples::environment(), stdout, stderr)
}

/// [`run_in`] with an explicit environment: where `sjs test` and `sjs docs` look for
/// the runtime the tests run on (`PATH`, and what a package runner leaves behind).
pub fn run_in_env(
    args: Vec<OsString>,
    cwd: &Path,
    vars: &[(String, String)],
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> u8 {
    run_on(args, cwd, vars, Box::new(io::empty()), stdout, stderr)
}

/// [`run_in_env`] with what is on standard input: the client of `sjs lsp`, which
/// is the one command that reads it.
pub fn run_on(
    args: Vec<OsString>,
    cwd: &Path,
    vars: &[(String, String)],
    input: Box<dyn Read + Send>,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> u8 {
    match try_run(args, (cwd, vars), input, stdout, stderr) {
        Ok(outcome) => exit_code(outcome),
        Err(error) => report_internal(stderr, &error),
    }
}

fn try_run(
    args: Vec<OsString>,
    (cwd, vars): (&Path, &[(String, String)]),
    input: Box<dyn Read + Send>,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> io::Result<Outcome> {
    let mut arguments = Vec::new();
    for arg in args {
        match arg.into_string() {
            Ok(text) => arguments.push(text),
            Err(bad) => {
                writeln!(
                    stderr,
                    "sjs: argument is not valid UTF-8: {}",
                    bad.to_string_lossy()
                )?;
                return Ok(Outcome::Usage);
            }
        }
    }
    if arguments.is_empty() {
        stdout.write_all(command_list().as_bytes())?;
        return Ok(Outcome::Clean);
    }
    let invocation = match parse(&arguments) {
        Ok(invocation) => invocation,
        Err(error) => return report_usage(stderr, &error),
    };
    if invocation.help {
        stdout.write_all(help_text(invocation.command).as_bytes())?;
        return Ok(Outcome::Clean);
    }
    let options = match Options::from_invocation(&invocation, cwd) {
        Ok(options) => options,
        Err(OptionsError::Usage(error)) => return report_usage(stderr, &error),
        Err(error @ OptionsError::Io { .. }) => {
            writeln!(stderr, "sjs: {error}")?;
            return Ok(Outcome::Internal);
        }
    };
    dispatch(&invocation, &options, (cwd, vars), input, stdout, stderr)
}

fn dispatch(
    invocation: &Invocation,
    options: &Options,
    (cwd, vars): (&Path, &[(String, String)]),
    input: Box<dyn Read + Send>,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> io::Result<Outcome> {
    match options.command {
        Command::Help => run_help(invocation, stdout, stderr),
        Command::Build => build::run(options, cwd, stdout, stderr),
        Command::Lint => lint::run(options, cwd, input, stdout),
        Command::Format => format::run(options, cwd, stdout, stderr),
        Command::Test => test::run(options, cwd, vars, stdout, stderr),
        Command::Map => map::run(options, cwd, stdout),
        Command::Docs => docs::run(options, cwd, vars, stdout),
        Command::Lsp => lsp::run(cwd, input, stdout, stderr),
    }
}

/// `sjs help` lists the commands; `sjs help <command>` prints that command's help (§13.8).
fn run_help(
    invocation: &Invocation,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> io::Result<Outcome> {
    match invocation.positionals.as_slice() {
        [] => {
            stdout.write_all(command_list().as_bytes())?;
            Ok(Outcome::Clean)
        }
        [name] => match name.parse::<Command>() {
            Ok(command) => {
                stdout.write_all(help_text(command).as_bytes())?;
                Ok(Outcome::Clean)
            }
            Err(error) => report_usage(stderr, &UsageError::UnknownCommand(error.text)),
        },
        [_, extra, ..] => report_usage(
            stderr,
            &UsageError::UnknownFlag(Command::Help, extra.clone()),
        ),
    }
}

fn report_usage(stderr: &mut dyn Write, error: &UsageError) -> io::Result<Outcome> {
    // One write: a second write after a failed first one is a branch no test can reach.
    let help = error.command().map_or_else(command_list, usage_text);
    let text = format!("sjs: {error}\n\n{help}");
    stderr.write_all(text.as_bytes())?;
    Ok(Outcome::Usage)
}

fn report_internal(stderr: &mut dyn Write, error: &io::Error) -> u8 {
    // The report itself may fail (that is how we got here); the exit code still says 70.
    let _ = writeln!(stderr, "sjs: internal failure: {error}");
    EXIT_INTERNAL
}

#[cfg(test)]
mod tests {
    use super::{command_list, help_text, run_in, Command, EXIT_INTERNAL, EXIT_OK, EXIT_USAGE};
    use sjs_testkit::fs::TempDir;
    use std::ffi::OsString;
    use std::io::{self, Write};

    fn args(list: &[&str]) -> Vec<OsString> {
        list.iter().map(OsString::from).collect()
    }

    fn text(bytes: &[u8]) -> String {
        String::from_utf8(bytes.to_vec()).expect("sjs prints UTF-8")
    }

    /// A directory holding `src/index.js`, so every command finds its default root.
    fn project() -> TempDir {
        let dir = TempDir::new("cli").expect("temp dir");
        dir.write("src/index.js", "export const A = 1\n")
            .expect("write");
        dir
    }

    /// Runs in `dir` and returns `(exit code, stdout, stderr)`.
    fn sjs_in(dir: &TempDir, list: &[&str]) -> (u8, String, String) {
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let code = run_in(args(list), dir.path(), &mut out, &mut err);
        (code, text(&out), text(&err))
    }

    /// Runs in a fresh project directory.
    fn sjs(list: &[&str]) -> (u8, String, String) {
        sjs_in(&project(), list)
    }

    #[test]
    fn no_arguments_lists_the_commands_on_stdout_and_exits_zero() {
        assert_eq!(sjs(&[]), (EXIT_OK, command_list(), String::new()));
    }

    #[test]
    fn help_in_every_spelling_prints_the_same_text_and_exits_zero() {
        assert_eq!(sjs(&["help"]), (EXIT_OK, command_list(), String::new()));
        assert_eq!(sjs(&["--help"]), (EXIT_OK, command_list(), String::new()));
        for command in Command::ALL {
            let expected = (EXIT_OK, help_text(command), String::new());
            assert_eq!(
                sjs(&[command.name(), "--help"]),
                expected,
                "sjs {command} --help"
            );
            assert_eq!(
                sjs(&["help", command.name()]),
                expected,
                "sjs help {command}"
            );
            assert_eq!(
                sjs(&["--help", command.name()]),
                expected,
                "sjs --help {command}"
            );
            assert_eq!(
                sjs(&[command.name(), "--help", "--help"]),
                expected,
                "repeated --help"
            );
        }
        assert_eq!(
            sjs(&["build", "src/index.js", "--out", "x", "--help"]),
            (EXIT_OK, help_text(Command::Build), String::new()),
            "--help wins over everything else that parses"
        );
        let empty = TempDir::new("cli").expect("temp dir");
        assert_eq!(
            sjs_in(&empty, &["lint", "--help"]).0,
            EXIT_OK,
            "--help needs no root"
        );
    }

    #[test]
    fn usage_errors_exit_two_and_print_the_relevant_help_on_stderr() {
        let (code, out, err) = sjs(&["Lint"]);
        assert_eq!((code, out), (EXIT_USAGE, String::new()));
        assert!(
            err.starts_with("sjs: unknown command \"Lint\"\n\n"),
            "{err}"
        );
        assert!(err.ends_with(&command_list()), "{err}");

        let (code, out, err) = sjs(&["lint", "--target", "node"]);
        assert_eq!((code, out), (EXIT_USAGE, String::new()));
        assert!(
            err.starts_with("sjs: sjs lint does not accept \"--target\"\n\n"),
            "{err}"
        );
        assert!(err.ends_with(&super::usage_text(Command::Lint)), "{err}");

        for (list, first_line) in [
            (
                &["build", "--out="][..],
                "sjs: sjs build: --out= has an empty value",
            ),
            (
                &["build", "--out"][..],
                "sjs: sjs build: --out needs a value",
            ),
            (
                &["build", "--json", "--json"][..],
                "sjs: sjs build: --json given twice",
            ),
            (
                &["build", "--json=1"][..],
                "sjs: sjs build: --json takes no value",
            ),
            (&["help", "bogus"][..], "sjs: unknown command \"bogus\""),
            (
                &["help", "lint", "extra"][..],
                "sjs: sjs help does not accept \"extra\"",
            ),
            (
                &["help", "--json"][..],
                "sjs: sjs help does not accept \"--json\"",
            ),
            (
                &["map", "--format", "svg"][..],
                "sjs: sjs map: --format got \"svg\"; expected html, json, dot or md",
            ),
            (
                &["format", "--write", "--check"][..],
                "sjs: sjs format: --write and --check cannot be combined",
            ),
        ] {
            let (code, out, err) = sjs(list);
            assert_eq!((code, out), (EXIT_USAGE, String::new()), "{list:?}");
            assert_eq!(err.lines().next(), Some(first_line), "{list:?}: {err}");
        }
    }

    #[test]
    fn a_missing_root_or_entry_is_a_usage_error_naming_the_path() {
        let empty = TempDir::new("cli").expect("temp dir");
        let (code, out, err) = sjs_in(&empty, &["lint"]);
        assert_eq!((code, out), (EXIT_USAGE, String::new()));
        let root = empty.path().join("src").join("index.js");
        let first = format!(
            "sjs: no entry given and the default root {} does not exist",
            root.display()
        );
        assert_eq!(err.lines().next(), Some(first.as_str()));
        assert!(
            err.ends_with(&command_list()),
            "no command's help fits a missing root: {err}"
        );

        let (code, _, err) = sjs(&["lint", "nope.js"]);
        assert_eq!(code, EXIT_USAGE);
        assert!(err.starts_with("sjs: entry "), "{err}");
        assert!(err.contains("nope.js does not exist"), "{err}");
    }

    #[test]
    fn build_and_lint_run_the_passes_and_exit_by_what_they_find() {
        let dir = project();
        let (code, out, err) = sjs_in(&dir, &["lint"]);
        assert_eq!(
            (code, err.as_str()),
            (crate::EXIT_ERRORS, ""),
            "no doc comment: {out}"
        );
        let (code, built, err) = sjs_in(&dir, &["build"]);
        assert_eq!((code, err.as_str()), (crate::EXIT_ERRORS, ""));
        assert_eq!(built, out, "the same findings");
        assert!(dir.path().join("dist").join("report.json").is_file());
    }

    #[test]
    fn the_language_server_without_a_client_exits_seventy_saying_so() {
        // Nothing is on standard input here: the client is gone before it came.
        let command = Command::Lsp;
        let (code, out, err) = sjs(&[command.name()]);
        assert_eq!(code, EXIT_INTERNAL, "{command}");
        assert_eq!(out, "", "{command}");
        assert_eq!(
            err,
            "sjs lsp: the client left without `shutdown` and `exit`\n"
        );
        let dir = project();
        dir.write("--weird.js", "").expect("write");
        let (code, _, err) = sjs_in(&dir, &["lsp", "--", "--weird.js"]);
        assert_eq!(
            code, EXIT_INTERNAL,
            "an entry named --weird.js is accepted, and no client is there: {err}"
        );
        let (code, _, err) = sjs_in(&dir, &["docs", "--format", "md", "--", "--weird.js"]);
        assert_ne!(code, EXIT_INTERNAL, "{err}");
        let (code, _, err) = sjs_in(&dir, &["map", "--", "--weird.js"]);
        assert_eq!(code, EXIT_OK, "and a command that has landed runs: {err}");
    }

    #[cfg(unix)]
    #[test]
    fn an_io_failure_while_resolving_options_exits_seventy() {
        use std::os::unix::fs::PermissionsExt;
        let dir = project();
        let locked = dir.mkdir("src/locked").expect("mkdir");
        std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o000)).expect("chmod");
        let (code, out, err) = sjs_in(&dir, &["test"]);
        let mut sink = Vec::new();
        let broken_code = run_in(args(&["test"]), dir.path(), &mut sink, &mut Broken);
        std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o755))
            .expect("chmod back");
        assert_eq!((code, out), (EXIT_INTERNAL, String::new()));
        assert!(err.starts_with("sjs: ") && err.contains("locked"), "{err}");
        assert_eq!(
            broken_code, EXIT_INTERNAL,
            "even when the report cannot be written"
        );
    }

    #[cfg(unix)]
    #[test]
    fn a_non_utf8_argument_is_a_usage_error_not_an_internal_failure() {
        use std::os::unix::ffi::OsStringExt;
        let bad = OsString::from_vec(vec![b'l', 0xff, b'x']);
        let (mut out, mut err) = (Vec::new(), Vec::new());
        assert_eq!(
            run_in(vec![bad], project().path(), &mut out, &mut err),
            EXIT_USAGE
        );
        assert_eq!(text(&out), "");
        assert!(text(&err).contains("not valid UTF-8"));
    }

    struct Broken;

    impl Write for Broken {
        fn write(&mut self, _: &[u8]) -> io::Result<usize> {
            Err(io::Error::other("stream is closed"))
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn write_failures_on_stdout_are_internal_failures() {
        let dir = project();
        for list in [
            &[][..],
            &["help"][..],
            &["help", "lint"][..],
            &["lint", "--help"][..],
            &["lint"][..],
        ] {
            let mut err = Vec::new();
            assert_eq!(
                run_in(args(list), dir.path(), &mut Broken, &mut err),
                EXIT_INTERNAL,
                "{list:?}"
            );
            assert!(text(&err).contains("stream is closed"), "{list:?}");
        }
        assert!(
            Broken.flush().is_ok(),
            "flushing a broken writer is harmless"
        );
    }

    #[test]
    fn write_failures_on_stderr_still_exit_seventy() {
        let dir = project();
        for list in [
            &["lsp"][..],
            &["Lint"][..],
            &["lint", "--bogus"][..],
            &["help", "bogus"][..],
            &["help", "a", "b"][..],
        ] {
            let mut out = Vec::new();
            assert_eq!(
                run_in(args(list), dir.path(), &mut out, &mut Broken),
                EXIT_INTERNAL,
                "{list:?}"
            );
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_write_failure_while_reporting_a_bad_argument_still_exits_seventy() {
        use std::os::unix::ffi::OsStringExt;
        let bad = OsString::from_vec(vec![0xff]);
        let mut out = Vec::new();
        assert_eq!(
            run_in(vec![bad], project().path(), &mut out, &mut Broken),
            EXIT_INTERNAL
        );
        assert!(out.is_empty(), "nothing reaches stdout on a usage error");
    }
}
