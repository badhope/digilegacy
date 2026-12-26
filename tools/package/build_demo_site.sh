#!/usr/bin/env bash
# Build a backend-free static demo site using the generated mock client.
# The output is UI demo data only: no real vault, no write token, no API.
set -euo pipefail
ROOT=$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)
OUT="$ROOT/packages/digilegacy-demo-site"
ZIP="$ROOT/packages/digilegacy-demo-site.zip"

if [[ ! -d "$ROOT/web/node_modules" ]]; then
  echo "installing Web dependencies"
  (cd "$ROOT/web" && npm ci)
fi
echo "building static demo (VITE_USE_MOCK=true)"
(cd "$ROOT/web" && VITE_USE_MOCK=true npx vite build --outDir dist-demo --emptyOutDir)
rm -rf "$OUT" "$ZIP"
mkdir -p "$OUT"
cp -R "$ROOT/web/dist-demo/." "$OUT/"
# GitHub Pages / static hosts serve 404.html for unknown paths; the SPA router
# uses history mode, so /first-day and /procedures resolve to index.html.
cp "$OUT/index.html" "$OUT/404.html"
cat > "$OUT/README.txt" <<'TXT'
DigiLegacy 静态演示站（mock 模式）
====================================
这是纯前端 UI 演示：所有数据来自内置 mock，不连接任何真实后端，不保存真实资料。
部署：把本目录全部文件上传到任意静态站点根路径（Cloudflare Pages / Vercel / GitHub Pages 等）。
说明：单页路由使用 history 模式；已附 404.html 作为静态托管回退。若托管在子路径，请先调整 Vite base。
边界：该演示不含真实写入、通知、SMTP、加密库或真实家庭数据；正式使用请安装完整版。
TXT
(cd "$ROOT/packages" && rm -f digilegacy-demo-site.zip && zip -qr "$(basename "$ZIP")" "$(basename "$OUT")")
echo "demo site: $OUT"
echo "zip: $ZIP"
