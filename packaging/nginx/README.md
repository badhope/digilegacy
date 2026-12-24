# nginx reverse proxy

`digilegacy.conf.example` is a same-origin server block for the Web console and
the API.

1. Copy it into your nginx `http {}` configuration.
2. Set `root` to the installed `web/` directory (for example
   `/opt/digilegacy/web`).
3. Set `server_name`, listen address and TLS certificates.
4. Keep `/api/` on the same origin as the SPA; the frontend uses relative API
   paths.
5. Run `nginx -t` and reload only after it passes.

The sample does not terminate TLS itself; add `listen 443 ssl`,
`ssl_certificate` and `ssl_certificate_key` in front of it, or terminate TLS at
an upstream load balancer. If a proxy is placed in front of the outbound
connection probes, see the runbook: those probes deliberately bypass
`HTTP_PROXY` and `HTTPS_PROXY`.

## Family handoff page (`/family/`)

Set `DIGILEGACY_PUBLIC_URL` to the public origin of this deployment (for
example `https://digilegacy.example.com`, no trailing slash) when starting the
API. The final trigger notice embeds `<DIGILEGACY_PUBLIC_URL>/family/<token>`;
without the variable the notice only carries the relative path, which the
family cannot open on its own.

`/family/` must be proxied to the API (the example block does this) instead of
falling through to the SPA. The page is read-only, requires no login, and is
served with `Cache-Control: no-store`, `Referrer-Policy: no-referrer`,
`X-Robots-Tag: noindex, nofollow` and a no-script CSP. A check-in or a manual
revoke closes the link; an unknown or revoked link returns a plain 404 page.
