#!/usr/bin/env bash
# Build the Windows x86_64 portable zip from cross-compiled binaries + Web console.
# Requires: target-win/x86_64-pc-windows-gnu/release/{digilegacy-server,digilegacy-cli,digilegacy-mcp}.exe
# and a built web/dist. Text/resources are copied as-is; no mock data is bundled.
set -euo pipefail
ROOT=$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)
VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' "$ROOT/Cargo.toml" | head -1)
BIN="$ROOT/target-win/x86_64-pc-windows-gnu/release"
STAGE="$ROOT/build/package/digilegacy-$VERSION-windows-x86_64"
OUT="$ROOT/packages"
NAME="digilegacy-$VERSION-windows-x86_64"
ARCHIVE="$OUT/$NAME.zip"

for f in digilegacy-server.exe digilegacy-cli.exe digilegacy-mcp.exe; do
  [[ -f "$BIN/$f" ]] || { echo "missing $BIN/$f (cross-compile first)"; exit 1; }
done
[[ -f "$ROOT/web/dist/index.html" ]] || { echo "missing web/dist; run cd web && npm run build"; exit 1; }

rm -rf "$STAGE"
mkdir -p "$STAGE/bin" "$STAGE/web" "$STAGE/content" "$STAGE/docs" "$STAGE/licenses" "$STAGE/tools"
install -m 0644 "$BIN/digilegacy-server.exe" "$STAGE/bin/digilegacy-server.exe"
install -m 0644 "$BIN/digilegacy-cli.exe" "$STAGE/bin/digilegacy-cli.exe"
install -m 0644 "$BIN/digilegacy-mcp.exe" "$STAGE/bin/digilegacy-mcp.exe"
install -m 0644 "$ROOT/tools/local_model_server.py" "$STAGE/tools/local_model_server.py"
if [[ -d "$BIN" ]]; then
  # Include MinGW runtime DLLs when the cross linker produced dynamic deps.
  for dll in "$BIN"/*.dll; do
    [[ -f "$dll" ]] && install -m 0644 "$dll" "$STAGE/bin/$(basename "$dll")"
  done
fi
cp -R "$ROOT/web/dist/." "$STAGE/web/"
cp -R "$ROOT/content/." "$STAGE/content/"
cp -R "$ROOT/docs/operations" "$STAGE/docs/operations"
if [[ -d "$ROOT/docs/zh-CN/operations" ]]; then
  mkdir -p "$STAGE/docs/zh-CN"
  cp -R "$ROOT/docs/zh-CN/operations" "$STAGE/docs/zh-CN/operations"
fi
install -m 0644 "$ROOT/platforms/windows/Start-DigiLegacy.cmd" "$STAGE/Start-DigiLegacy.cmd"
install -m 0644 "$ROOT/platforms/windows/Start-DigiLegacy.ps1" "$STAGE/Start-DigiLegacy.ps1"
install -m 0644 "$ROOT/platforms/windows/Stop-DigiLegacy.cmd" "$STAGE/Stop-DigiLegacy.cmd"
install -m 0644 "$ROOT/platforms/windows/Stop-DigiLegacy.ps1" "$STAGE/Stop-DigiLegacy.ps1"
install -m 0644 "$ROOT/platforms/windows/README-使用说明.txt" "$STAGE/README-使用说明.txt"
install -m 0644 "$ROOT/CHANGELOG.md" "$STAGE/CHANGELOG.md"
install -m 0644 "$ROOT/SECURITY.md" "$STAGE/SECURITY.md"
[[ -f "$ROOT/LICENSE" ]] && install -m 0644 "$ROOT/LICENSE" "$STAGE/LICENSE"
printf '%s\n' "$VERSION" > "$STAGE/VERSION"

# Optional compatibility note in the archive.
cat > "$STAGE/README.txt" <<'TXT'
DigiLegacy for Windows (portable)
1. Extract the whole folder, then double-click Start-DigiLegacy.cmd.
2. The launcher keeps data in %LOCALAPPDATA%\DigiLegacy and opens the console at http://127.0.0.1:8787.
3. Stop with Stop-DigiLegacy.cmd. See README-使用说明.txt for details and safety boundaries.
TXT

mkdir -p "$OUT"
rm -f "$ARCHIVE" "$ARCHIVE.sha256"
( cd "$(dirname "$STAGE")" && zip -qr "$ARCHIVE" "$(basename "$STAGE")" )
( cd "$OUT" && sha256sum "$(basename "$ARCHIVE")" > "$(basename "$ARCHIVE").sha256" )
echo "archive: $ARCHIVE"
cat "$ARCHIVE.sha256"
du -h "$ARCHIVE" | awk '{print "size: "$1}'
