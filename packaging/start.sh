#!/usr/bin/env bash
set -euo pipefail

OPEN_BROWSER=auto
for arg in "$@"; do
  case "$arg" in
    --open) OPEN_BROWSER=1 ;;
    --no-open) OPEN_BROWSER=0 ;;
    *)
      echo "unknown option: $arg (supported: --open, --no-open)" >&2
      exit 2
      ;;
  esac
done

PREFIX=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
ENV_FILE="$PREFIX/etc/digilegacy.env"
PID_FILE="$PREFIX/run/digilegacy.pid"
LOG_FILE="$PREFIX/log/server.log"

[[ -f "$ENV_FILE" ]] || {
  echo "missing $ENV_FILE; run the installer first" >&2
  exit 1
}

set -a
# shellcheck disable=SC1090
. "$ENV_FILE"
set +a

bind=${DIGILEGACY_BIND:-127.0.0.1:8787}
check_host=${bind%:*}
check_port=${bind##*:}
case "$check_host" in
  0.0.0.0|"") check_host=127.0.0.1 ;;
  "::"|"[::]") check_host=::1 ;;
esac
url_host=$check_host
if [[ "$check_host" == "::1" ]]; then
  url_host="[::1]"
fi
base_url="http://$url_host:$check_port"

print_access() {
  echo "DigiLegacy is ready at $base_url (pid $1)"
  echo "web console: $base_url"
  local token=${DIGILEGACY_API_TOKEN:-}
  if [[ -n "$token" && "$token" != *[!A-Za-z0-9._~-]* ]]; then
    local local_link="$base_url/#token=$token"
    echo "local sign-in link (auto-connects this browser session): $local_link"
    echo "note: the link contains the local write token; do not forward it."
    local should_open=$OPEN_BROWSER
    if [[ "$should_open" == "auto" ]]; then
      if [[ -n "${DISPLAY:-}" || -n "${WAYLAND_DISPLAY:-}" ]]; then
        should_open=1
      else
        should_open=0
      fi
    fi
    if [[ "$should_open" == "1" ]]; then
      if command -v xdg-open >/dev/null 2>&1; then
        xdg-open "$local_link" >/dev/null 2>&1 || true
      elif command -v open >/dev/null 2>&1; then
        open "$local_link" >/dev/null 2>&1 || true
      fi
    fi
  else
    echo "open $base_url and paste the write token from $ENV_FILE in Settings -> Security & data"
  fi
}

if [[ -f "$PID_FILE" ]]; then
  pid=$(cat "$PID_FILE")
  if [[ "$pid" =~ ^[0-9]+$ ]] && kill -0 "$pid" 2>/dev/null; then
    echo "DigiLegacy is already running (pid $pid)"
    print_access "$pid"
    exit 0
  fi
  rm -f "$PID_FILE"
fi

install -d -m 0755 "$PREFIX/log" "$PREFIX/run"
nohup "$PREFIX/bin/digilegacy-server" >>"$LOG_FILE" 2>&1 &
pid=$!
echo "$pid" >"$PID_FILE"

ready=0
for _ in $(seq 1 40); do
  if ! kill -0 "$pid" 2>/dev/null; then
    echo "server exited during startup; see $LOG_FILE" >&2
    tail -20 "$LOG_FILE" >&2 || true
    rm -f "$PID_FILE"
    exit 1
  fi
  if command -v curl >/dev/null 2>&1; then
    if curl -fsS "$base_url/api/v1/health" >/dev/null 2>&1; then
      ready=1
      break
    fi
  elif "$PREFIX/bin/digilegacy-cli" health --json >/dev/null 2>&1; then
    ready=1
    break
  fi
  sleep 0.25
done

if [[ "$ready" != "1" ]]; then
  echo "server did not become ready; see $LOG_FILE" >&2
  tail -20 "$LOG_FILE" >&2 || true
  exit 1
fi

print_access "$pid"
