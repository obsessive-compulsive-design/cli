#!/bin/sh
# Packages the extension as a .vsix, which is a zip of the extension's files with
# a manifest beside them. It needs `zip` and nothing else.
#
#   sh editors/vscode/package.sh            writes target/sjs-vscode-<version>.vsix
#   code --install-extension target/sjs-vscode-<version>.vsix
set -eu

here=$(cd "$(dirname "$0")" && pwd)
repo=$(cd "$here/../.." && pwd)
field() {
  sed -n "s/^  \"$1\": \"\(.*\)\",\{0,1\}$/\1/p" "$here/package.json" | head -1
}
name=$(field name)
version=$(field version)
publisher=$(field publisher)
engine=$(sed -n 's/^    "vscode": "\(.*\)"$/\1/p' "$here/package.json")
[ -n "$name" ] && [ -n "$version" ] && [ -n "$publisher" ] && [ -n "$engine" ] || {
  echo "package.json: no name, version, publisher or engine" >&2
  exit 1
}

out=$repo/target/$name-$version.vsix
stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
mkdir -p "$stage/extension" "$repo/target"
cp "$here/package.json" "$here/extension.js" "$here/client.js" "$here/README.md" "$here/icon.png" \
  "$stage/extension/"
mkdir -p "$stage/extension/framing/src"
cp "$here/framing/package.json" "$stage/extension/framing/"
cp "$here/framing/src/index.js" "$stage/extension/framing/src/"
cp "$repo/LICENSE" "$stage/extension/LICENSE.txt"

cat > "$stage/[Content_Types].xml" <<XML
<?xml version="1.0" encoding="utf-8"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension=".json" ContentType="application/json"/><Default Extension=".js" ContentType="application/javascript"/><Default Extension=".md" ContentType="text/markdown"/><Default Extension=".txt" ContentType="text/plain"/><Default Extension=".png" ContentType="image/png"/><Default Extension=".vsixmanifest" ContentType="text/xml"/></Types>
XML

cat > "$stage/extension.vsixmanifest" <<XML
<?xml version="1.0" encoding="utf-8"?>
<PackageManifest Version="2.0.0" xmlns="http://schemas.microsoft.com/developer/vsx-schema/2011" xmlns:d="http://schemas.microsoft.com/developer/vsx-schema-design/2011">
  <Metadata>
    <Identity Language="en-US" Id="$name" Version="$version" Publisher="$publisher"/>
    <DisplayName>sjs</DisplayName>
    <Description xml:space="preserve">Strict JavaScript in the editor, from sjs lsp.</Description>
    <Categories>Linters,Formatters,Programming Languages</Categories>
    <Properties>
      <Property Id="Microsoft.VisualStudio.Code.Engine" Value="$engine"/>
      <Property Id="Microsoft.VisualStudio.Code.ExtensionKind" Value="workspace"/>
    </Properties>
    <License>extension/LICENSE.txt</License>
    <Icon>extension/icon.png</Icon>
  </Metadata>
  <Installation>
    <InstallationTarget Id="Microsoft.VisualStudio.Code"/>
  </Installation>
  <Dependencies/>
  <Assets>
    <Asset Type="Microsoft.VisualStudio.Code.Manifest" Path="extension/package.json" Addressable="true"/>
    <Asset Type="Microsoft.VisualStudio.Services.Content.Details" Path="extension/README.md" Addressable="true"/>
    <Asset Type="Microsoft.VisualStudio.Services.Content.License" Path="extension/LICENSE.txt" Addressable="true"/>
    <Asset Type="Microsoft.VisualStudio.Services.Icons.Default" Path="extension/icon.png" Addressable="true"/>
  </Assets>
</PackageManifest>
XML

rm -f "$out"
(cd "$stage" && zip -q -r -X "$out" "[Content_Types].xml" extension.vsixmanifest extension)
echo "$out"
