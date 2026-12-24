# DigiLegacy

English | [简体中文](README.zh-CN.md)

Self-hosted digital legacy planning for the accounts, files and property you leave behind. Map what you own, name who receives it, define when it is released, and export instructions your family can actually use.

[Documentation](docs/README.md) · [Architecture](docs/ARCHITECTURE.md) · [Contributing](CONTRIBUTING.md) · [Security](SECURITY.md)

## What it covers

- **Assets.** A practical inventory of accounts, subscriptions, devices and other digital property, with the inheritance rules for each platform.
- **Planning.** Heirs, an executor and a release chain that records check-ins and can pause before anything is delivered.
- **Delivery.** Reports, checklists, legal templates and a family toolkit generated from the same records.
- **Handoff.** When the trigger chain reaches final delivery, the final notice carries a read-only family link: no account needed to read the asset list, steps and deliverables. A check-in or manual revoke closes it immediately.
- **Automation.** An Agent that can read, plan and draft. Any action that changes data waits for human approval.
- **Operations.** Encrypted connections, notification channels, background jobs and an audit hash chain.

Sensitive fields are encrypted before they reach the database, and exports are blocked while the vault is locked.

## Screenshots

**Family handoff (0.0.36)**

| Handoff section after trigger | The page a family member opens |
| :---: | :---: |
| ![Handoff links with access counts and revoke action](docs/assets/screenshots/0.0.36/handoff-released.png) | ![Family handoff page on desktop](docs/assets/screenshots/0.0.36/family-desktop.png) |
| Link state, access count and two-step revoke | Holder, boundary notice, heir contacts and all four deliverables, no account needed |
| **Readiness checklist before trigger** | **Family page on a phone** |
| ![Handoff readiness checklist before final delivery](docs/assets/screenshots/0.0.36/handoff-pending.png) | ![Family handoff page at 390px](docs/assets/screenshots/0.0.36/family-mobile.png) |
| Four prerequisites, each linked to where it is fixed | Print-friendly and readable at 390px |

**Family drill (0.0.35)**

| Six questions answered from the family's side | History and blocker comparison |
| :---: | :---: |
| ![Family drill form with six checks](docs/assets/screenshots/0.0.35/drill-form.png) | ![Drill history with blocker comparison](docs/assets/screenshots/0.0.35/drill-history-after.png) |
| All six checks must be answered before saving; blockers and suggestions are kept | Two runs are compared directly on blockers |

**Asset list and depth-field entry**

| Asset list | Single-record form |
| :---: | :---: |
| ![Asset list with type filters](docs/assets/screenshots/0.0.34/asset-list.png) | ![Asset form with depth fields expanded](docs/assets/screenshots/0.0.34/asset-form-depth.png) |
| Type filters and archived state | Base fields plus the expanded depth fields |

**Valuation and permanent delete**

| Asset detail | Delete confirmation |
| :---: | :---: |
| ![Asset detail with valuation basis and beneficiary](docs/assets/screenshots/0.0.34/asset-detail.png) | ![Permanent delete confirmation for an archived asset](docs/assets/screenshots/0.0.34/delete-confirm.png) |
| Valuation basis, ownership and beneficiary details | Permanent delete after archive, with confirmation |

Screens taken from the 0.0.36, 0.0.35 and 0.0.34 browser acceptance runs against isolated demo databases.

## How it works

```text
Web console        CLI        MCP        HTTP clients
      \             |          |            /
       \            |          |           /
        └────── Platform API / CommandBus ──────┘
                           |
                 domains and application
                           |
              store · security · integrations
                           |
                 audit · jobs · approvals
```

Every entry point calls the same command layer. Commands are declared once in `contracts/` and generated into Rust, TypeScript, OpenAPI and tool manifests, so the interfaces stay in sync. The backend is a Rust modular monolith; the console is Vue 3; storage is SQLCipher with field-level encryption for secrets and personal data.

## Quick start

You need Rust, Node.js and a C toolchain for SQLCipher.

```bash
node tools/generate.mjs

DIGILEGACY_BIND=127.0.0.1:8787 \
DIGILEGACY_API_TOKEN=change-me \
DIGILEGACY_PUBLIC_URL=https://digilegacy.example.com \
cargo run -p digilegacy-server

cd web
npm install
npm run dev
```

Open `http://127.0.0.1:5173`. Write actions use the token configured in **Settings → Connections**. `DIGILEGACY_PUBLIC_URL` is the public origin of the deployment (no trailing slash); the family handoff link in the final notice is prefixed with it. Without it the notice only carries the relative path `/family/<token>`, which you must join with your platform URL before forwarding.

CLI and MCP are local entry points too:

```bash
cargo run -p digilegacy-cli -- health
cargo run -p digilegacy-cli -- commands --json

printf '%s\n' \
  '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}' \
  '{"jsonrpc":"2.0","id":2,"method":"tools/list"}' \
  | cargo run -p digilegacy-mcp
```

## Repository layout

```text
core/          domain logic, contracts, storage, security, integrations
apps/          HTTP server, CLI and MCP entry points
web/           Vue console
contracts/     commands, tools, errors, schemas and generated OpenAPI
content/       policy data and translations
docs/          product, architecture, operations and delivery docs
tools/         generators, architecture checks and release gates
```

## Documentation

- [Documentation index](docs/README.md)
- [Product positioning](docs/POSITIONING.md)
- [Architecture](docs/ARCHITECTURE.md)
- [Verification and release gates](docs/VERIFICATION.md)
- [Operations](docs/operations/README.md)
- [Governance](docs/GOVERNANCE.md)
- [简体中文文档](docs/zh-CN/README.md)

## Contributing

Read [CONTRIBUTING.md](CONTRIBUTING.md) before changing a command, schema or policy. Report security issues through [SECURITY.md](SECURITY.md), not a public issue.

## License

MIT. See [LICENSE](LICENSE).
