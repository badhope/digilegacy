# Runbook

This runbook assumes a single-node deployment with the database, key files and
CLI on the same host. Commands use `digilegacy-cli`; from a source checkout the
equivalent is `cargo run -q -p digilegacy-cli --`.

## Environment

Set these variables in a root-owned `0600` environment file. Do not put secrets
in a repository, shell history or the unit file.

| Variable | Required | Meaning |
|---|---|---|
| `DIGILEGACY_DB` | Recommended | Absolute database path, e.g. `/var/lib/digilegacy/digilegacy.db`. Defaults to `data/digilegacy.db` relative to the working directory. |
| `DIGILEGACY_DB_KEY_FILE` | For encrypted deployments | 32-byte SQLCipher key file. Losing it makes the database unreadable; back it up separately from the database. |
| `DIGILEGACY_CONFIG_KEY_FILE` | Optional | Separate key for encrypted connection config. If absent, a domain key is derived from the database key. |
| `DIGILEGACY_BIND` | Yes | API and Web console bind address, default `127.0.0.1:8787`. Use a reverse proxy for public remote access. |
| `DIGILEGACY_WEB_DIR` | Optional | Built Web console directory; defaults to the installed `<prefix>/web` or source `web/dist`. Without it the server stays API-only. |
| `DIGILEGACY_API_TOKEN` | For writes | Bearer token required by write routes. Without it, write routes stay closed. |
| `DIGILEGACY_ALLOW_PRIVATE_NETWORK` | Only for LAN integrations | `1`, `true` or `yes` allows private-network outbound URLs after DNS resolution. Cloud metadata remains blocked. |
| `DIGILEGACY_OUTBOUND_ALLOWLIST` | Optional | Comma-separated host allowlist, e.g. `smtp.example.com,*.feishu.cn`. When set, all other outbound hosts are refused before DNS resolution. |
| `DIGILEGACY_ALLOWED_HOSTS` | For domain or reverse-proxy access | Comma-separated hostnames accepted in the HTTP `Host` header besides `localhost` / `*.localhost` and IP literals, e.g. `legacy.example.com`. The host in `DIGILEGACY_PUBLIC_URL` is allowed automatically. Any other `Host` gets `403 FORBIDDEN` (DNS-rebinding guard). |
| `DIGILEGACY_POLICY_URL` / `TOKEN` | Optional | Fallback remote policy feed. Prefer a saved `policy` connection. |
| `DIGILEGACY_SMTP_*`, `DIGILEGACY_WEBHOOK_*` | Optional | Fallback notification endpoints. Prefer saved connections. |

### Host header guard (DNS rebinding)

Read APIs require no bearer token, so a local server must not answer arbitrary
hostnames that an attacker page can point at `127.0.0.1` via DNS rebinding.
Requests whose `Host` is `localhost`, `*.localhost`, an IPv4/IPv6 literal, or a
host listed in `DIGILEGACY_ALLOWED_HOSTS` / `DIGILEGACY_PUBLIC_URL` are served;
any other `Host` is rejected with `403 FORBIDDEN`. When nginx forwards
`proxy_set_header Host $host`, add the public domain to
`DIGILEGACY_ALLOWED_HOSTS` (or set `DIGILEGACY_PUBLIC_URL`) or every proxied
request will fail. Requests without a `Host` header (HTTP/1.0) are left to the
route handlers; browsers always send one.

### Outbound network

Connection tests, policy sync and SMTP delivery resolve the destination once,
check every returned address, then connect to that pinned set. This closes the
DNS-rebinding window between validation and connect. Private addresses require
`DIGILEGACY_ALLOW_PRIVATE_NETWORK`; cloud metadata addresses are always refused.
The outbound clients ignore `HTTP_PROXY` / `HTTPS_PROXY` and `NO_PROXY` on
purpose, because a proxy would resolve the target again. If the deployment
requires an egress proxy, terminate the connection at a controlled proxy and
allowlist the proxy separately; do not point these clients at one.

Set `DIGILEGACY_OUTBOUND_ALLOWLIST` in production to the exact mail, webhook,
Feishu and WeCom hosts in use. Wildcards match subdomains only
(`*.example.com` does not match `example.com` itself).

### DNS-rebinding drill

The resolver is covered by unit tests, but the end-to-end behaviour can be
reproduced in an isolated user/network/mount namespace:

```bash
cargo build -p digilegacy-security --example dns_rebind_probe
unshare -Urnm python3 tools/security/dns_rebind_drill.py
```

The drill starts a fake DNS server on `127.0.0.1:53` and a TCP service on
`8.8.8.8`. The probe resolves `rebind.test` once, the DNS answer is changed to
`10.0.0.1`, and the probe must still connect to the originally validated
`8.8.8.8` with exactly one A query. A second process resolving after the change
must be rejected. It is a test-only drill from a source checkout; it needs Linux user
namespaces and must not run against a production resolver.

Start the API:

```bash
set -a
. /etc/digilegacy.env
set +a
exec /opt/digilegacy/bin/digilegacy-server
```

Health check:

```bash
curl -fsS http://127.0.0.1:8787/api/v1/health
```

Expected fields include `success: true`, `schemaVersion: 22` and `tables: 34`.
A health response proves the process can open the store; it does not prove the
write token or outbound integrations work.

**Local quick start:** after the release package's `digilegacy-start`, the API
serves `<prefix>/web` from the same origin and prints `http://127.0.0.1:8787/`
plus a local sign-in link (`#token=…`, kept only in the browser session and
removed from the address bar). Local use needs no nginx; public deployments
should still terminate TLS and proxy both `/api/` and `/family/`.

## Always-on guardian mode (making the family page actually reachable)

Local/portable packages are for organizing, checkups, drills and exporting the offline handoff pack. **If the computer is off, asleep or offline, the family page is unreachable and missed check-ins are not evaluated.** For an automatic trigger + family claim flow, run the same `digilegacy-server` on an always-on device or cloud host:

1. Run it under systemd or another supervisor with a persistent data directory and scheduled checkpoint backups.
2. Bind only `127.0.0.1:8787`, terminate TLS at nginx/Caddy and proxy `/api/`, `/family/` and the static Web; add rate limiting at the proxy. Set `DIGILEGACY_PUBLIC_URL=https://your-domain` (no trailing slash); its host is automatically accepted, or list the domain in `DIGILEGACY_ALLOWED_HOSTS`.
3. Open the console with the `#token=…` link and complete “Set up the vault” (or run `digilegacy security init`), then store the recovery code offline.
4. Configure SMTP or Feishu/WeCom/Webhook under Settings → Connections and send a test; send a test final notification. The family link plaintext appears only in that notification, never again in the console.
5. Enable DMS, set the check-in interval and stage waits; every check-in revokes old links and re-arms. The background worker advances stages and delivers the final notification when check-ins lapse.
6. Test one claim link from a phone on cellular data (not home Wi-Fi), confirm read-only rendering, then revoke it or check in. Do not use real secrets in a test.
7. Keep an offline fallback pack (Deliverables → Family handoff page → Download offline pack) printed or on an encrypted USB drive. It is the only fallback when the service, domain or hosting is unavailable.

Link lifetime: valid for 90 days from issue; after the first visit it expires after 30 days without another visit, refreshed on each visit; check-in or manual revoke closes it immediately.

## Daily checks

```bash
# Process and API
curl -fsS http://127.0.0.1:8787/api/v1/health

# HTTP counters and latency buckets since process start
curl -fsS -H "Authorization: Bearer $DIGILEGACY_API_TOKEN" \
  http://127.0.0.1:8787/api/v1/metrics

# Backup freshness and recovery state
digilegacy-cli security status --json

# Schema, integrity and audit chain (writes one audit row)
digilegacy-cli diagnostics export --allow-write --json
```

Acceptance:

- health succeeds
- `audit.valid` is `true`
- `lastBackupAt` is no older than 24 hours
- no unexpected 5xx burst in the proxy log

## Checkpoints and backup

A checkpoint is an authenticated copy of the database plus a manifest. The
manifest stores SHA-256 and, when the database key is available, an HMAC over
the metadata. Checkpoints stay beside the live database under `checkpoints/`;
at most 12 are retained.

```bash
# Create before an upgrade, migration or risky repair
digilegacy-cli security checkpoint --label before-upgrade --json

# List checkpoints and their absolute paths
digilegacy-cli security checkpoints --json

# Verify size, hash and HMAC without writing
digilegacy-cli security verify <checkpoint-id> --json
```

The command uses a WAL checkpoint before copying, so it is safe while the API
is running. It writes a `backup.create` audit record and updates
`security status`'s `lastBackupAt`.

Checkpoints are also manageable from the Web console (Settings → Security)
and the HTTP commands `security.checkpoint.{list,create,verify,export,restore}`
(CLI `invoke security.checkpoint.list` works too). Responses never expose
server paths; write commands require the bearer token. `export` returns a JSON
bundle (`fileName`, `manifest`, `databaseBase64`, `size`, `sha256`) for
off-site archiving. `restore` only **schedules** a restore: it writes
`.restore-pending.json` beside the database, and the next server start verifies
the checkpoint, removes `-wal`/`-shm`, swaps the database in, and records
`backup.restore`. The **local CLI commands** (`security checkpoint`,
`security checkpoints`, `security verify`) still run directly against the
store for cron jobs and offline recovery. Checkpoint commands are not exposed
as MCP tools.

Daily schedule example (adjust paths and user):

```cron
0 3 * * * cd /opt/digilegacy && set -a && . /etc/digilegacy.env && set +a && /opt/digilegacy/bin/digilegacy-cli security checkpoint --label scheduled >> /var/log/digilegacy/checkpoint.log 2>&1
```

Keep the key file backed up separately. A checkpoint without the matching key is
cryptographically useless.

## Demo mode and handoff checkup

`handoff.checkup` (`GET /api/v1/checkup`) reads the holder profile, active assets with their platform names, heirs and drill runs, then scores readiness deterministically: 100 minus 25 per critical gap, 8 per warning and 3 per note. It returns findings with severity, whether the Agent can fix them, and up to five fix steps. The Agent only proposes a field-level `assets.update` (beneficiary and contact for an asset); nothing changes until the approval is decided.

`deliver.export` also accepts `kind: "handoff"` to write a single self-contained offline family handoff pack (`digilegacy-handoff-<timestamp>.html`): the same zero-script HTML as the family page, with holder, asset mix, contacts, all four deliverables and print CSS, but labelled as an offline copy that does not expire or auto-update. It is generated from the current records and does not require the trigger link to be released; treat the file like the handoff packet itself and share it only with trusted family.

The sample-family demo is an isolated-instance aid, not a production import. `demo.status` (`GET /api/v1/demo`) reports whether demo mode is active; `demo.load` seeds 林建国, two heirs and six assets only when the database is blank or already in demo mode (otherwise `INVALID_ARGS`); `demo.reset` clears only demo records and re-seeds; `demo.trigger` writes four trigger events and a notification draft with a real `/family/<token>` link inside one transaction and marks `demo.triggered`. No email is actually sent. `demo.load` clears 21 business tables (audit log is kept) so only use it on a fresh or demo instance. Never enable demo mode on a production database.

## Restore

Restore is deliberately gated and verified: overwriting a live database is
the highest-risk operation in the product. From the Web console or
`security.checkpoint.restore`, the restore is **queued** and applied only when
the service restarts (`.restore-pending.json`); stop writes before restarting,
then confirm `backup.restore` in the audit log and re-check health and core
records. For a fully offline recovery, or when the service cannot start, use the
manual procedure below.

1. Declare a maintenance window and stop the API. Confirm the port is closed.
2. Take a final checkpoint if the database is still readable.
3. Load the same environment file the service uses.
4. List checkpoints and verify the chosen one:
   ```bash
   digilegacy-cli security checkpoints --json
   digilegacy-cli security verify <checkpoint-id> --json
   ```
5. Copy the verified `.db` file to a new target, for example
   `/var/lib/digilegacy/restore/digilegacy.db`. Do not copy over the live file
   yet.
6. Start a temporary API on a spare port with `DIGILEGACY_DB` pointing at the
   restored copy and the same key file. Check:
   ```bash
   DIGILEGACY_BIND=127.0.0.1:8788 DIGILEGACY_DB=/var/lib/digilegacy/restore/digilegacy.db \
     /opt/digilegacy/bin/digilegacy-server
   curl -fsS http://127.0.0.1:8788/api/v1/health
   ```
7. Run a read smoke: open the overview, read one asset, confirm the audit count,
   then run `digilegacy-cli diagnostics export --allow-write --json` against the
   restored copy and require `audit.valid: true`.
8. Stop the temporary API. Move the old live database, `-wal` and `-shm` files
   to an incident directory. Move the restored database into the live path.
9. Start the real service and repeat health and read smoke.
10. Create a fresh checkpoint labelled `after-restore` and record the incident,
    restore duration and chosen checkpoint ID.

If step 6 or 9 fails, stop and put the old database back. Do not run two
processes against the same database file.

## Common failures

| Symptom | Check | Action |
|---|---|---|
| `401` / `403` on a write | `DIGILEGACY_API_TOKEN` and the Web write token | Set the same token on the server and in Settings → Connections. Do not disable the gate. |
| `unable to open database file` | Path, ownership, free space, key file | Fix permissions or restore from a verified checkpoint. Never delete the key file to "make it open". |
| `file is not a database` | Wrong key file or corrupted copy | Use the matching key. Verify the checkpoint before restoring. |
| Policy sync fails | URL allowlist, HMAC key, `If-None-Match`, remote status | Check the feed with `curl`; keep the library unchanged until a candidate is approved. |
| SMTP or webhook test fails | DNS, TLS, token, provider status | Use the connection test row; do not bypass certificate checks. |
| Approval queue grows | Worker process, `jobs.get`, `approvals.list` | Restart the server after a checkpoint; do not approve in bulk to clear a backlog. |
| Audit chain invalid | `diagnostics.export` → `audit.valid=false` | Stop writes, preserve the database, open an incident, restore the last verified checkpoint. |
| Health is green but reads fail | Key/config mismatch, store lock | Check logs and `diagnostics.export`; health alone is not a read proof. |

## Drills

Run these on a throwaway database, never on the live one:

- **Capacity:** seed 1,000 assets, 250 heirs and 10,000 audit rows with
  `cargo run -q -p digilegacy-server --example seed_reference`, then run
  `tools/bench/capacity.py` with `--strict`. The latest result is in
  `docs/operations/measurements/`.
- **Restore:** create a checkpoint, copy its `.db`, start a temporary instance,
  probe health and counts, and verify the audit chain. The 2026-11-20 drill
  reached healthy in 158 ms and verified 10,120 audit rows.
- **Notifications:** use a real SMTP or webhook account and record acceptance
  and final delivery separately. Local TLS tests prove the handshake only.

Record the dataset size, build version, host, result file and elapsed time. A
drill without those fields is not evidence.

## Upgrade and rollback

1. Create a `before-upgrade` checkpoint and verify it.
2. Run `./tools/verify.sh` on the new build.
3. Stop the API.
4. Keep the old binary and database until the new instance passes health and
   read smoke.
5. Run migrations against the live copy only after the checkpoint is verified.
6. If schema or read smoke fails, stop, restore the pre-upgrade checkpoint and
   start the old binary. Record the failed version and schema in the incident.

Never run a migration on a database that has no verified checkpoint.

## Incident handoff

Record:

- start time, detection source and affected entry points
- last successful health check
- chosen checkpoint ID and `security verify` result
- restore start/end time and RTO
- data loss window (time between last checkpoint and incident)
- follow-up action and owner

Do not paste tokens, key bytes, personal asset values or connection passwords
into the incident ticket.
