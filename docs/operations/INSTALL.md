# Install, upgrade and uninstall

The release archive is the single-node deployment shape: one API process, the
CLI and MCP binaries, static Web assets, policy content and the operations docs.

## Build the archive

```bash
./tools/package/build.sh
```

Output goes to `packages/digilegacy-<version>-linux-<arch>.tar.gz` plus a
`.sha256` file. The build uses the checked-in `web/package-lock.json` when
`web/node_modules` is absent, then runs the same release build used by the
verification gate.

## Fresh install

```bash
tar -xzf packages/digilegacy-0.0.42-linux-x86_64.tar.gz -C /tmp
cd /tmp/digilegacy-0.0.42
./install.sh --prefix /opt/digilegacy --data-dir /var/lib/digilegacy
/opt/digilegacy/bin/digilegacy-start
```

`digilegacy-start` prints the Web address and a local sign-in link
(`http://127.0.0.1:8787/#token=…`), and opens it with `xdg-open` when a desktop
session is available; the console keeps the token in sessionStorage and removes
it from the address bar. Treat the local link as a secret and do not forward
it. Pass `--no-open` to skip opening the browser.

The installer is idempotent for an upgrade: it replaces binaries, Web assets,
content and docs, but keeps `etc/digilegacy.env` and the data directory. It
creates the write token once and never prints it.

`DIGILEGACY_ALLOW_PRIVATE_NETWORK` and `DIGILEGACY_OUTBOUND_ALLOWLIST` are not
set by the installer. Add them to the environment file when the deployment uses
LAN integrations or an explicit outbound host list.

## Web console

By default the API serves the built console from the same origin: installed
layouts use `<prefix>/web`, and `DIGILEGACY_WEB_DIR` overrides it. Local use
needs no nginx; open `http://127.0.0.1:8787/` after start. Unknown `/api/*`
paths keep the JSON 404 contract, `/family/*` keeps its HTML contract, Vue
history routes fall back to `index.html`, and missing `/assets/*` files return
404 with long-lived cache headers for existing assets.

Public HTTPS deployments can still use the same-origin nginx sample at
`<prefix>/share/nginx/digilegacy.conf.example` (source:
`packaging/nginx/digilegacy.conf.example`). Set `root` to the installed `web/`
directory and proxy both `/api/` and `/family/`. The abbreviated example is:

```nginx
server {
  listen 443 ssl;
  server_name digilegacy.example.com;

  root /opt/digilegacy/web;
  index index.html;

  location / {
    try_files $uri $uri/ /index.html;
  }

  location /api/ {
    proxy_pass http://127.0.0.1:8787;
    proxy_set_header Host $host;
    proxy_set_header X-Forwarded-Proto $scheme;
  }

  location /family/ {
    proxy_pass http://127.0.0.1:8787;
    proxy_set_header Host $host;
    proxy_set_header X-Forwarded-Proto $scheme;
  }
}
```

Because nginx forwards `Host $host`, add the public domain to
`DIGILEGACY_ALLOWED_HOSTS` (or set `DIGILEGACY_PUBLIC_URL=https://digilegacy.example.com`);
the server rejects unknown `Host` headers with `403 FORBIDDEN` to stop DNS
rebinding against the loopback port. Local `localhost` / IP access needs no
configuration.

The console calls same-origin `/api`, so do not set `VITE_API_BASE` to a
different origin unless CORS is added deliberately. The sample was checked with
nginx 1.18.0: `/`, `/settings`, `/api/v1/health` and a hashed asset all returned
200, and the security/cache headers matched the sample. Evidence:
`docs/operations/measurements/proxy-2026-11-20.json`.

> Security note: the `#token=` fragment is never sent to the server and is
> removed from the address bar after the console reads it (query `?token=`
> links are ignored and scrubbed, never stored), but it briefly
> appears in the browser/terminal. Only use the local link printed by
> `digilegacy-start` on a trusted machine and never paste it into chats, tickets
> or screenshots. On a shared host you do not trust, pass `--no-open` and paste
> the token manually in Settings.

## Export and checkpoint

```bash
set -a; . /opt/digilegacy/etc/digilegacy.env; set +a
/opt/digilegacy/bin/digilegacy-cli diagnostics export --allow-write --json
/opt/digilegacy/bin/digilegacy-cli security checkpoint --label pre-upgrade --json
/opt/digilegacy/bin/digilegacy-cli security verify <id> --json
```

`diagnostics export` is structural and sanitized; it is not a full data export.
For migration or disaster recovery, copy the database and both key files while
the server is stopped, or use the offline checkpoint procedure in the runbook.

## Upgrade

1. Take a verified checkpoint and record its id.
2. Stop the server: `digilegacy-stop`.
3. Extract the new archive and run `install.sh` with the same `--prefix` and
   `--data-dir`.
4. Start and check `/api/v1/health`, `/api/v1/metrics` and a read route.
5. If the new version fails, stop it, restore the old binaries or the checkpoint
   following the offline runbook.

## Uninstall

```bash
/opt/digilegacy/bin/digilegacy-uninstall
```

The default removes the installation but preserves the data directory and copies
`db.key` / `config.key` into `<data>/keys/`. A later reinstall with the same
`--data-dir` restores those keys before the health check, so the preserved
database remains readable. `--purge-data` removes the data directory too; only
use it after a verified backup.
