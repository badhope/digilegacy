# ADR-0005：恢复份额口令使用分级 Argon2id 参数

[English](../../adr/0005-kdf-tiers.md) | 简体中文

- 状态：Accepted
- 日期：2026-12-30
- 相关：SEC-03 恢复与 Shamir、对标学习 R1 / C-02

## 背景

保险库解锁使用 Argon2id v3 盐串（`v3.<m>.<t>.<p>.<salt>`），默认参数 `m=19 MiB, t=2, p=1`，这是按低端笔记本上「解锁要快」标定的；参数写进盐串本身，解析上限为 `64 MiB / t10 / p4`（`core/security/src/crypto.rs` 的 `MAX_ARGON2_*`）。

恢复份额口令（`core/security/src/shares.rs`，SEC-03）保护的是切分前的数据密钥。纸面份额 + 加密封装是一个**离线**攻击面：拍到卡片的人可以脱离 DigiLegacy 直接暴力猜口令，而用户自选口令的熵通常低于主密码。这里沿用交互档参数没有安全余量。参照项目 lastsignal 正是为这类场景把 KDF 成本调得明显高于交互默认值（见 `docs/benchmark/R1-crypto-recovery.md` C-02）。

## 决策

保持一种盐格式，划分两档成本：

| 档位 | 参数 | 使用位置 |
|---|---|---|
| 标准档（`generate_salt_v3`） | `m=19 MiB, t=2, p=1` | 保险库主密码（交互解锁） |
| 强化档（`generate_salt_v3_strong`） | `m=64 MiB, t=3, p=1` | 恢复包共享口令（`shares.rs` 的 `build_payload`） |

两档都把参数序列化进同一个 `v3.<m>.<t>.<p>.<salt>` 字符串，`parse_kdf_params` / `derive_from_salt` 无需升版本即可解析；现有 `MAX_ARGON2_M_COST = 64 MiB` 的上限下，旧版本也能恢复强化档创建的恢复包。常量与强化档由单测钉死（`test_strong_v3_salt_is_self_describing`），防止后续改动悄悄调低。

## 替代方案

- 把全局默认直接提到 64 MiB：每次交互解锁都变慢，破坏 SEC-01「1000 条资产解锁 < 300 ms」的验收基线，老设备也会被迫重算。
- 新开 v4 盐格式：没有必要，v3 盐串本身就自描述参数。
- 份额继续用标准档：纸面份额的离线暴力成本值得更强的一档，而代价只在生成/恢复恢复包时付一次。

## 后果

- `security.shares.create` / `security.shares.recover` 的内存（约 64 MiB）与耗时约为一次主密码解锁的 3 倍——只在生成恢复包与真正恢复时发生，可接受。
- 已发出的旧恢复包继续可用：恢复时按各自盐串里的参数派生，仍在解析上限内。
- 恢复码封套（`recovery.rs`）与检查点暂留标准档，待做同类的离线攻击面分析后再决定。