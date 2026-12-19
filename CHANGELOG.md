# Changelog

## 0.1.0 — 2026-12-19

- 首次發布白鼻心（`baibixin`）0.1.0：台灣在地個資遮罩、確定性去識別化（HMAC-SHA256 假名）與 JSONB 規則驅動批次脫敏 PostgreSQL 19 Rust (`pgrx 0.19.5`) 擴充套件。
- 提供 15 支 `IMMUTABLE PARALLEL SAFE` 公開函式：10 支第一層遮罩函式、4 支第二層去識別化／泛化／確定性加噪函式、1 支第三層 JSONB 遞迴脫敏函式。
- 純 Rust 實作 RFC 2104 HMAC-SHA256，與 `pgcrypto` 輸出完全一致；不產生任何有效身分證號。
- 完成 `cargo test --lib`（15 / 15）、PostgreSQL 19.0 `tests/verify.sql`（119 / 119）與 `baibixin_portable` 2,551 × 3 三方對照驗證。
