# ADR-0005: Tiered Argon2id parameters for recovery-share passphrases

- Status: Accepted
- Date: 2026-12-30

## Context

Vault unlock uses Argon2id v3 salts (`v3.<m>.<t>.<p>.<salt>`) with `m=19 MiB, t=2, p=1`. That calibration targets interactive unlock latency on low-end laptops and is written into the salt string, so parameters are self-describing and can be parsed up to `64 MiB / t10 / p4` (`MAX_ARGON2_*` in `core/security/src/crypto.rs`).

Recovery-share passphrases (`core/security/src/shares.rs`, SEC-03) protect the data key before it is split into Shamir shares. A paper share plus an encrypted payload is an **offline** attack surface: an attacker who photographs the cards can brute-force the passphrase without touching DigiLegacy, and user-chosen passphrases are lower entropy than a master password chosen for the vault. Reusing the interactive tier there buys little safety margin.

The lastsignal reference project raises its KDF cost well above interactive defaults for exactly this reason (see `docs/benchmark/R1-crypto-recovery.md`, C-02).

## Decision

Keep one salt format and two cost tiers:

| Tier | Parameters | Used by |
|---|---|---|
| Standard (`generate_salt_v3`) | `m=19 MiB, t=2, p=1` | Vault master password (interactive unlock) |
| Strong (`generate_salt_v3_strong`) | `m=64 MiB, t=3, p=1` | Recovery-share kit passphrase (`build_payload` in `shares.rs`) |

Both tiers serialize their parameters into the same `v3.<m>.<t>.<p>.<salt>` string, so `parse_kdf_params` / `derive_from_salt` accept either without a format bump, and older builds at the current `MAX_ARGON2_M_COST = 64 MiB` can still recover kits created on this tier. The constants and the strong tier are pinned by unit tests (`test_strong_v3_salt_is_self_describing`) so a future edit cannot silently lower them.

## Alternatives considered

- Raise the global default to 64 MiB. Rejected: slows every interactive unlock, breaks the "1000 assets unlock < 300 ms" SEC-01 budget on reference hardware, and would silently re-key on old devices.
- Introduce a v4 salt format. Rejected: no need; the v3 string is already self-describing.
- Leave shares at the standard tier. Rejected: offline brute-force economics on paper shares deserve the stronger tier, and the cost is paid once per kit at creation / recovery.

## Consequences

- `security.shares.create` and `security.shares.recover` are roughly 3× heavier in memory (~64 MiB) and time than a password unlock — acceptable for an operation that only happens at kit creation and at recovery.
- Existing kits keep working: recovery re-derives with the parameters stored in their own salt string and remains compatible with the parse bounds.
- Recovery-code seals (`recovery.rs`) and checkpoints stay on the standard tier until they receive the same offline-attack analysis.