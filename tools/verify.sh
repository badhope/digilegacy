#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."

if [ -f "$HOME/.cargo/env" ]; then
  # shellcheck disable=SC1090
  source "$HOME/.cargo/env"
fi

echo "== contracts =="
if [ ! -d node_modules/ajv ]; then
  echo "installing root tool dependencies (Ajv)..."
  npm ci --no-audit --no-fund
fi
node tools/generate.mjs --check
node tools/arch-check.mjs

echo "== ops tools =="
python3 -m py_compile \
  tools/policies/source_audit.py \
  tools/package/clean_drill.py \
  tools/bench/capacity.py \
  tools/local_model_server.py \
  tools/visual/quick_start.py \
  tools/visual/redesign_051.py \
  tools/visual/passcode_052.py \
  tools/visual/quick_check.py \
  tools/visual/drill_scenario.py \
  tools/visual/first_day.py \
  tools/visual/procedures.py \
  tools/visual/gate.py \
  tools/visual/responsive_056.py \
  tools/visual/responsive_057.py \
  tools/visual/responsive_059.py \
  tools/visual/responsive_060.py \
  tools/visual/responsive_061.py \
  tools/visual/responsive_062.py \
  tools/visual/responsive_063.py \
  tools/visual/ollama_smoke.py \
  tools/visual/smtp_trigger.py \
  tools/visual/benchmark_r5_mcp_models.py \
  tools/visual/benchmark_r6_frontend_a11y.py \
  tools/procedures/link_check.py

echo "== rust =="
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace

echo "== web =="
(
  cd web
  npm run typecheck
  npm test
  npm run build
)
node tools/bench/web-budget.mjs

echo "== browser gate =="
cargo build -p digilegacy-server --quiet
python3 tools/visual/gate.py --server-bin "${CARGO_TARGET_DIR:-target}/debug/digilegacy-server"

echo "verify: OK"
