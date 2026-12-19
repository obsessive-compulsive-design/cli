# sjs for VS Code

Strict JavaScript in the editor, from `sjs lsp`:

- every finding of `sjs lint` as you type (E-codes as errors, S-codes as warnings);
- a quick fix for each style finding a tool may apply;
- Format Document, and format on save, with the layout of `sjs format`;
- hover with the inferred type, and signature help;
- go to definition, find references, and document and workspace symbols.

The extension has no dependency. `client.js` is the protocol client, and
`extension.js` connects it to the editor.

## Requirements

The extension runs the `sjs` compiler, which is installed apart from it. With a
Rust toolchain:

```sh
cargo install --git https://github.com/obsessive-compulsive-design/cli sjs-cli
```

That puts `sjs` in `~/.cargo/bin`, where the extension looks for it when it is
not on the `PATH`. To run another copy, set `sjs.path`.

## Settings

| Setting      | Default | What it does |
| ------------ | ------- | ------------ |
| `sjs.enable` | `true`  | Checks the JavaScript files of a folder. Turn it off in the workspace settings of a project that is not written for sjs. |
| `sjs.path`   | `sjs`   | The program to run. A bare `sjs` is looked for on the `PATH`, then in `~/.cargo/bin`. A path may start with `~/` or have `${workspaceFolder}` in it. |

For a project written for sjs, these workspace settings (`.vscode/settings.json`)
make sjs the formatter and silence the editor's own JavaScript checks:

```json
{
  "[javascript]": {
    "editor.defaultFormatter": "sjs.sjs-vscode",
    "editor.formatOnSave": true
  },
  "javascript.validate.enable": false
}
```

A file with a syntax error (E000 or E001) is not formatted, as with `sjs format`.

## Commands

- **sjs: Restart Language Server** stops the servers and starts them again.
- **sjs: Show Output** shows what the extension and the server logged.

One server runs for each workspace folder that has a JavaScript file open, with
the folder as the root of the program (`src/index.js` under it, and every open
file).

## From source

In a checkout of the repository, to install the compiler and the extension as
they are there:

```sh
cargo install --path crates/sjs-cli
sh editors/vscode/package.sh
code --install-extension target/sjs-vscode-0.1.0.vsix
```

To work on the extension, start an editor with
`code --extensionDevelopmentPath=$PWD/editors/vscode`. `package.sh` needs `zip`
and nothing else.

## Tests

```sh
cargo build -p sjs-cli
node --test editors/vscode/test/client.test.js   # the client, against the server
sh editors/vscode/test/vscode.sh                 # the extension, inside VS Code
```

The second opens a VS Code window of its own, with its own settings and no other
extension, and closes it when the suite ends.
