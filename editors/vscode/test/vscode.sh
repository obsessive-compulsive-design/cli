#!/bin/sh
# Runs test/suite.js inside VS Code: an editor of its own (its own settings and
# no other extension), on a copy of test/fixture. It opens a window while it runs.
#
#   sh test/vscode.sh
#
# VSCODE names the editor's program and SJS the `sjs` to run, when they are not
# the usual application and the debug build of this repository.
set -eu

here=$(cd "$(dirname "$0")/.." && pwd)
repo=$(cd "$here/../.." && pwd)
editor=${VSCODE:-/Applications/Visual Studio Code.app/Contents/MacOS/Code}
[ -x "$editor" ] || editor="/Applications/Visual Studio Code.app/Contents/MacOS/Electron"
sjs=${SJS:-$repo/target/debug/sjs}
[ -x "$sjs" ] || { echo "no sjs at $sjs: run \`cargo build -p sjs-cli\`" >&2; exit 2; }

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
cp -R "$here/test/fixture" "$work/project"
mkdir -p "$work/project/.vscode"
cat > "$work/project/.vscode/settings.json" <<JSON
{
  "sjs.path": "$sjs",
  "[javascript]": { "editor.defaultFormatter": "sjs.sjs-vscode", "editor.formatOnSave": true }
}
JSON

status=0
SJS_TEST_REPORT="$work/report" "$editor" \
  --extensionDevelopmentPath="$here" \
  --extensionTestsPath="$here/test/suite.js" \
  --user-data-dir="$work/data" \
  --extensions-dir="$work/extensions" \
  --disable-workspace-trust --disable-updates --skip-welcome --skip-release-notes \
  "$work/project" > "$work/editor.log" 2>&1 || status=$?

if [ -f "$work/report" ]; then
  cat "$work/report"
else
  echo "the suite did not run (the editor exited with $status):" >&2
  tail -20 "$work/editor.log" >&2
  exit 1
fi
if [ "$(head -1 "$work/report")" = passed ] && [ "$status" -eq 0 ]; then
  exit 0
fi
# What the extension and the editor logged, to say why.
find "$work/data/logs" -name '*sjs*' -exec cat {} + >&2 2>/dev/null || true
grep -i "sjs" "$work/editor.log" | tail -20 >&2 || true
find "$work/data/logs" -name 'exthost.log' -exec tail -30 {} + >&2 2>/dev/null || true
exit 1
