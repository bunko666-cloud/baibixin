# 白鼻心（baibixin）

<p align="center">
  <img src="assets/baibixin-logo.png" alt="白鼻心 baibixin Logo" width="220" />
</p>

<p align="center">
  <img src="assets/baibixin-hero.png" alt="白鼻心 baibixin — PostgreSQL 台灣個資原位脫敏、確定性假名與 JSONB 批次遮罩" width="760" />
</p>

**台灣野生動物 × PostgreSQL 擴充家族第 8 號成員**

**PostgreSQL 19 台灣在地個資遮罩、確定性去識別化（HMAC-SHA256 假名）與 JSONB 規則驅動批次脫敏擴充套件（Rust / `pgrx`）**

> 沒有安裝原生 Rust 擴充權限、或使用雲端託管 PostgreSQL（RDS / Aurora / Cloud SQL / PG 14–19）？請使用 100% 語意對齊、零 `pgcrypto` 依賴的純 SQL / PL/pgSQL 可攜版：**[baibixin_portable](https://github.com/bunko666-cloud/baibixin_portable)**（支援 plain SQL、`CREATE EXTENSION` 與 `pg_tle`）。

## 設計哲學

`baibixin`（白鼻心，Formosan masked palm civet）延續台灣野生動物 PostgreSQL 擴充家族的核心理念：**以函數式純函式（`IMMUTABLE` + `PARALLEL SAFE`）讓運算直接在 PostgreSQL 記憶體中貼近資料執行**，不需將大量個資序列化搬運至應用層處理後再寫回資料庫。

- **全部 15 支公開函式皆為 `IMMUTABLE PARALLEL SAFE`**：可直接用於 `VIEW`、物化檢視、`COPY TO` 測試資料匯出與平行查詢。
- **台灣在地語意優先**：內建台灣常見複姓（歐陽、司徒、諸葛、范姜、張簡等 42 個）、身分證與新舊式居留證格式遮罩、手機與市話（含 `+886` 與全形數字保留字形）、縣市／鄉鎮市區／路街段三層地址遮罩、新舊式車牌、發票手機條碼與 8 碼統一編號。
- **純 Rust RFC 2104 HMAC-SHA256**：零外部加密 crate 依賴，輸出與 PostgreSQL `pgcrypto` 的 `hmac(..., 'sha256')` 前 16 碼完全一致，可用於跨表 `JOIN` / `GROUP BY` 去識別化，且不產生任何有效身分證號。
- **規則即資料（Rule-as-Data）**：`baibixin_mask_jsonb(doc, rules, secret_key)` 以 `jsonb` 規則表驅動任意深度的巢狀物件與陣列批次脫敏。

## 功能總覽（15 支 `IMMUTABLE PARALLEL SAFE` 函式）

### 第一層：台灣在地與通用格式遮罩（10 支）

| # | 函式簽章 | 說明與合成範例 |
|---|---|---|
| 1 | `baibixin_mask_tw_id(val text) -> text` | 身分證／新舊式居留證格式遮罩：`A100000000` → `A1******00` |
| 2 | `baibixin_mask_tw_name(val text) -> text` | 中文姓名（含 42 個複姓）與英文姓名遮罩：`張小明` → `張○明`、`歐陽修` → `歐陽○`、`范姜志明` → `范姜○明`、`John Smith` → `J*** S****` |
| 3 | `baibixin_mask_tw_phone(val text) -> text` | 台灣手機／市話（含 `+886`、分機、全形數字）：`0912-345-678` → `0912-***-678`、`02-2345-6789` → `02-****-6789` |
| 4 | `baibixin_mask_tw_address(val text, keep_level text DEFAULT 'district') -> text` | 三層地址遮罩（`city` / `district` / `road`）：`台北市大安區***` |
| 5 | `baibixin_mask_email(val text) -> text` | Email 帳號遮罩：`someone@example.com` → `so***@example.com` |
| 6 | `baibixin_mask_card(val text) -> text` | 卡片號碼保留分隔符遮罩：`4111-1111-1111-1234` → `4111-****-****-1234` |
| 7 | `baibixin_mask_bank_account(val text) -> text` | 銀行帳號（保留 3 碼銀行代碼與後 4 碼）：`004-1234-5678-9012` → `004-****-****-9012` |
| 8 | `baibixin_mask_tw_plate(val text) -> text` | 台灣新舊式車牌遮罩：`ABC-1234` → `AB*-**34` |
| 9 | `baibixin_mask_tw_carrier(val text) -> text` | 電子發票手機條碼遮罩：`/AB12+CD` → `/AB***CD` |
| 10 | `baibixin_mask_tw_tax_id(val text) -> text` | 8 碼統一編號遮罩：`12345678` → `12****78` |

### 第二層：確定性去識別化、泛化與加噪（4 支）

| # | 函式簽章 | 說明與合成範例 |
|---|---|---|
| 11 | `baibixin_pseudonym(val text, secret_key text, prefix text DEFAULT 'PSEUDO_') -> text` | RFC 2104 HMAC-SHA256 前 16 碼十六進位假名，支援跨表 `JOIN`（空金鑰回傳 SQLSTATE `22023`） |
| 12 | `baibixin_generalize_date(val date, granularity text DEFAULT 'month') -> date` | 日期泛化至 `month` / `quarter` / `year` / `decade` 起始日 |
| 13 | `baibixin_generalize_num(val float8, bucket_size float8) -> text` | 數值左閉右開區間分桶：`baibixin_generalize_num(65432, 10000)` → `[60000,70000)` |
| 14 | `baibixin_noise_num(val float8, scale float8, secret_key text, record_id text) -> float8` | 由 HMAC-SHA256 推導之可重現三角分布加噪（範圍 `[-scale, +scale]`） |

### 第三層：JSONB 規則驅動批次脫敏（1 支）

| # | 函式簽章 | 說明 |
|---|---|---|
| 15 | `baibixin_mask_jsonb(doc jsonb, rules jsonb, secret_key text DEFAULT NULL) -> jsonb` | 依 `rules` 遞迴走訪物件與陣列批次脫敏（支援 `tw_id`、`tw_name`、`tw_phone`、`tw_address[:level]`、`email`、`card`、`bank_account`、`tw_plate`、`tw_carrier`、`tw_tax_id`、`pseudonym[:prefix]`、`generalize_num:<bucket>`、`redact`） |

## 快速開始（PostgreSQL 19）

```bash
cd rust
cargo test --lib
cargo pgrx package --pg-config /usr/lib/postgresql/19/bin/pg_config
```

```sql
CREATE EXTENSION baibixin;

-- 合成測試資料範例
SELECT
  baibixin_mask_tw_name('范姜志明')           AS masked_name,
  baibixin_mask_tw_phone('0912-345-678')      AS masked_phone,
  baibixin_mask_tw_address('台北市大安區忠孝東路四段100號', 'district') AS masked_addr,
  baibixin_pseudonym('SYNTH-0001', 'demo-key') AS pseudo_id;

-- JSONB 批次脫敏
SELECT baibixin_mask_jsonb(
  '{"name":"歐陽修","phone":"0912-345-678","salary":65432,"cust_code":"SYNTH-0001"}'::jsonb,
  '{"name":"tw_name","phone":"tw_phone","salary":"generalize_num:10000","cust_code":"pseudonym"}'::jsonb,
  'demo-key'
);
```

## 實機驗證摘要

- **環境**：PostgreSQL 19.0（x86_64）+ `pgrx 0.19.5`
- **Rust 單元測試**：`cargo test --lib` 15 / 15 通過（含 NIST SHA-256 與 RFC 4231 HMAC-SHA256 標準向量）
- **SQL 整合驗證**：`tests/verify.sql` 119 / 119 通過、0 失敗，15 / 15 函式皆為 `IMMUTABLE PARALLEL SAFE`
- **可攜版三方對照**：與 [baibixin_portable](https://github.com/bunko666-cloud/baibixin_portable) 在 PG 19.0 完成 2,551 案例 × 3 種安裝模式（plain SQL / filesystem extension / `pg_tle`）100% 零差異驗證

詳細規格請見 [docs/DESIGN.md](docs/DESIGN.md)。

## 授權與貢獻者

- License: [Apache-2.0](LICENSE)
- Contributors: See [CONTRIBUTORS.md](CONTRIBUTORS.md)
