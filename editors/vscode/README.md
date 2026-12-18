# sjs for VS Code

Strict JavaScript in the editor, from `sjs lsp`:

- every finding of `sjs lint` as you type (E-codes as errors, S-codes as warnings);
- a quick fix for each style finding a tool may apply;
- Format Document, and format on save, with the layout of `sjs format`;
- hover with the inferred type, and signature help;
- go to definition, find references, and document and workspace symbols.

The extension has no dependency. `client.js` is the protocol client, and
`extension.js` connects it to the editor.

## Install

1. Install the compiler, from the root of this repository:

   ```sh
   cargo install --path crates/sjs-cli
   ```

2. Package the extension and install it:

   ```sh
   sh editors/vscode/package.sh
   code --install-extension target/sjs-vscode-0.1.0.vsix
   ```

3. Reload the editor's window.

To work on the extension itself, open `editors/vscode` in VS Code and press F5,
or start an editor with `code --extensionDevelopmentPath=$PWD/editors/vscode`.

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

## Tests

```sh
cargo build -p sjs-cli
node --test editors/vscode/test/client.test.js   # the client, against the server
sh editors/vscode/test/vscode.sh                 # the extension, inside VS Code
```

The second opens a VS Code window of its own, with its own settings and no other
extension, and closes it when the suite ends.
