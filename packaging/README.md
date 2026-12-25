# DigiLegacy release package

This archive contains the single-node DigiLegacy API, CLI and MCP entry points,
the built Web console, policy content and operations docs.

## Requirements

- Linux x86_64 (or the architecture named in the archive) with glibc.
- A writable install prefix and data directory.
- `curl` for the readiness check in `digilegacy-start`.

The API serves the Web console from the same origin by default (it finds
`<prefix>/web`, or `DIGILEGACY_WEB_DIR`). No reverse proxy is required for
local use: open `http://127.0.0.1:8787/` after start. For a public HTTPS
deployment, keep the optional same-origin nginx server block in
`share/nginx/digilegacy.conf.example` and proxy both `/api/` and `/family/`.

## Install

```bash
tar -xzf digilegacy-<version>-linux-x86_64.tar.gz
cd digilegacy-<version>
./install.sh --prefix "$HOME/digilegacy" --data-dir "$HOME/digilegacy-data"
"$HOME/digilegacy/bin/digilegacy-start"
```

The installer:

- copies binaries, Web assets, content, docs and the optional operations tools;
- creates `etc/digilegacy.env` with mode `0600` and a random write token;
- creates the data directory and initializes the current schema plus key files;
- never prints the write token.

`digilegacy-start` prints the Web address and a **local sign-in link** with the
token in the URL fragment (`#token=…`); the console consumes it into
sessionStorage and removes it from the address bar. The fragment is never sent
to the server, but treat the link as a local secret and do not forward it. On a
desktop session the script also opens it with `xdg-open`; pass `--no-open` to
disable that, or read the token manually:

```bash
sed -n 's/^DIGILEGACY_API_TOKEN=//p' "$HOME/digilegacy/etc/digilegacy.env"
```

## Start, check and stop

```bash
"$HOME/digilegacy/bin/digilegacy-start"
"$HOME/digilegacy/bin/digilegacy-cli" health --json
curl -fsS http://127.0.0.1:8787/api/v1/health
curl -fsS http://127.0.0.1:8787/ | head -5       # same-origin Web console
"$HOME/digilegacy/bin/digilegacy-stop"
```

For an upgrade, keep the same prefix and data directory. The installer keeps an
existing `etc/digilegacy.env`; stop the server before replacing binaries.

## Export and checkpoint

```bash
set -a; . "$HOME/digilegacy/etc/digilegacy.env"; set +a
"$HOME/digilegacy/bin/digilegacy-cli" diagnostics export --allow-write --json
"$HOME/digilegacy/bin/digilegacy-cli" security checkpoint --label pre-upgrade --json
```

`diagnostics export` is structural and sanitized. A checkpoint is written under
the database directory’s `checkpoints/` folder; verify it with
`security verify <id>`.

## Policy source worklist

The archive includes `tools/policies/source_audit.py`. It needs Python 3 and the
`requests` package, and writes a precheck JSON plus a CSV worklist under
`docs/operations/`. It does not verify policy text or change provenance; see
`docs/operations/POLICY-SOURCES.md`.

## Uninstall

```bash
"$HOME/digilegacy/bin/digilegacy-uninstall"
```

The default keeps the database and checkpoints. Add `--purge-data` only after a
verified backup exists.

## Family handoff URL

Pass `--public-url https://your.domain` to `install.sh` (new installs only; on
upgrade add `DIGILEGACY_PUBLIC_URL=https://your.domain` to
`etc/digilegacy.env` and restart). This is the public origin used in the final
trigger notice's read-only family link. Without it the notice carries only the
relative path `/family/<token>`, which family members cannot open by
themselves. The nginx sample already proxies `/family/` to the API.
