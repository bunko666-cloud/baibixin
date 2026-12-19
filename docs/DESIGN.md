# 白鼻心（`baibixin`）0.1.0 設計文件

> **台灣野生動物 × PostgreSQL 19 Rust 擴充家族第 8 號成員**
> 核心定位：專為台灣個資法、金融／醫療／電商企業設計的「資料庫內原位資料遮罩、確定性去識別化（假名化）與 JSONB 批次脫敏」純函式擴充套件。

> **範圍定案（2026-12-19 19:39 臺北，謙哥核可）**：採「去識別化／確定性假名」版本，共 **15 支**純函式；原規劃的「產生可通過檢核碼之格式保留假身分證」`baibixin_fake_tw_id` **已移除**，本套件不產生任何有效身分證號。跨表 `JOIN` / `GROUP BY` 一律改由 `baibixin_pseudonym` 的確定性 HMAC 假名達成。

## 1. 核心設計哲學
1. **運算貼近資料（Zero Data Movement）**：全部 15 支公開函式皆為 `IMMUTABLE`、`PARALLEL SAFE` 純函式，直接在 PostgreSQL 記憶體中對欄位或 `jsonb` 完成脫敏，可直接用於 `VIEW`、`COPY TO` 測試集匯出與即時查詢。
2. **台灣在地語意優先**：內建台灣常見複姓與冠夫姓（歐陽、司徒、諸葛、范姜、張簡等 42 個）、本國身分證與新舊式居留證格式、台灣手機／市話（含 `+886` 與全形數字）、台灣三層地址（縣市／鄉鎮市區／路街段）、新舊式車牌、統一發票手機條碼與 8 碼統一編號。
3. **確定性去識別化**：以標準 RFC 2104 `HMAC-SHA256`（純 Rust 實作，無外部 crypto crate）產生跨表一致的確定性假名；輸出與 PostgreSQL `pgcrypto` 的 `encode(hmac(val, key, 'sha256'), 'hex')` 前 16 碼完全一致，方便未來 `baibixin_portable` 直接以 pgcrypto 或純 SQL 重現。確定性加噪同樣由 HMAC 推導，查詢結果可重現、可快取。
4. **規則即資料（Rule-as-Data）**：`baibixin_mask_jsonb(doc, rules, secret_key)` 直接以 `jsonb` 規則表驅動巢狀物件與陣列批次脫敏。
5. **可攜版對齊（`baibixin_portable` 預備）**：無私有二進位自訂型別、全部使用標準 SQL 型別（`text`、`double precision`、`date`、`jsonb`），參數錯誤統一 `22023`（`invalid_parameter_value`），確保未來 `baibixin_portable`（純 SQL / PL/pgSQL，支援 PG 14–19 與 `pg_tle`）可達 100% 語意與結果一致。

## 2. 公開函式清單（v0.1.0，共 15 支）

### 第一層：台灣專屬個資格式遮罩（10 支）
| # | 函式簽章 | 規則與範例（皆為合成測試資料） |
|---|---|---|
| 1 | `baibixin_mask_tw_id(val text) -> text` | 去頭尾空白、字母轉大寫；10 碼且首碼為字母、第 2 碼為數字或字母（舊式居留證）、其餘為數字時，保留前 2 碼與後 2 碼、中間 6 碼以 `*` 遮罩：`A100000000` → `A1******00`、`AB00000000` → `AB******00`。格式不符時保守處理：長度 > 4 保留後 2 碼其餘全遮，否則全部遮罩 |
| 2 | `baibixin_mask_tw_name(val text) -> text` | 中文姓名以 `○` 遮罩：2 字 `王明` → `王○`；3 字單姓 `張小明` → `張○明`；複姓 `歐陽修` → `歐陽○`、`司徒小明` → `司徒○明`、`范姜志明` → `范姜○明`；4 字單姓 `陳美玲玲` → `陳○○玲`；1 字 → `○`。非中文（英文）姓名逐字保留每個單字首字母：`John Smith` → `J*** S****` |
| 3 | `baibixin_mask_tw_phone(val text) -> text` | 手機 `0912-345-678` → `0912-***-678`；`+886-912-345-678` → `+886-912-***-678`；市話 `02-2345-6789` → `02-****-6789`、`037-123456` → `037-**3456`；保留原分隔符與全形數字字形；`#`／分機以後原樣保留 |
| 4 | `baibixin_mask_tw_address(val text, keep_level text DEFAULT 'district') -> text` | `keep_level` 為 `city`／`district`／`road`，保留到該層級，其餘以 `***` 取代：`台北市***`／`台北市大安區***`／`台北市大安區忠孝東路四段***`；保留開頭郵遞區號；無法辨識縣市時整串回傳 `***` |
| 5 | `baibixin_mask_email(val text) -> text` | 帳號部分 ≥ 3 字保留前 2 字，否則保留 1 字，加 `***` 與網域：`someone@example.com` → `so***@example.com` |
| 6 | `baibixin_mask_card(val text) -> text` | ≥ 13 碼保留前 4 後 4；5–12 碼只保留後 4；≤ 4 碼全遮；保留 `-`／空白分隔：`4111-1111-1111-1234` → `4111-****-****-1234` |
| 7 | `baibixin_mask_bank_account(val text) -> text` | 保留後 4 碼，其餘數字遮罩；若以 3 碼數字加 `-` 開頭且至少有 2 個 `-`，視為銀行代碼保留：`004-1234-5678-9012` → `004-****-****-9012` |
| 8 | `baibixin_mask_tw_plate(val text) -> text` | 轉大寫；英文字母段遮最後 1 碼、數字段保留後 2 碼：`ABC-1234` → `AB*-**34`、`AB-1234` → `A*-**34`、`1234-AB` → `**34-A*` |
| 9 | `baibixin_mask_tw_carrier(val text) -> text` | 手機條碼 `/AB12+CD` → `/AB***CD`（保留 `/`、前 2 碼與後 2 碼） |
| 10 | `baibixin_mask_tw_tax_id(val text) -> text` | 8 碼統一編號 `12345678` → `12****78`；非 8 碼時保留後 2 碼其餘數字遮罩 |

### 第二層：確定性去識別化、泛化與加噪（4 支）
| # | 函式簽章 | 規則 |
|---|---|---|
| 11 | `baibixin_pseudonym(val text, secret_key text, prefix text DEFAULT 'PSEUDO_') -> text` | `prefix || substr(hex(HMAC-SHA256(secret_key, val)), 1, 16)`；同值同金鑰必得同假名，可跨表 `JOIN`；`secret_key` 為空字串 → `22023` |
| 12 | `baibixin_generalize_date(val date, granularity text DEFAULT 'month') -> date` | `month`／`quarter`／`year`／`decade`，回傳該區間第一天；`±infinity` 原樣回傳；其他粒度 → `22023` |
| 13 | `baibixin_generalize_num(val double precision, bucket_size double precision) -> text` | 回傳左閉右開區間標籤 `[lo,hi)`，`lo = floor(val / bucket_size) * bucket_size`：`65432, 10000` → `[60000,70000)`；`bucket_size` 非有限或 ≤ 0、`val` 非有限 → `22023` |
| 14 | `baibixin_noise_num(val double precision, scale double precision, secret_key text, record_id text) -> double precision` | 由 `HMAC-SHA256(secret_key, record_id)` 取前 16 bytes 產生兩個 [0,1) 均勻亂數，相加減 1 得 [-1,1] 三角分布，乘以 `scale` 後加到 `val`；同一紀錄永遠得到相同擾動；`scale` < 0 或非有限、`secret_key` 空字串 → `22023` |

### 第三層：JSONB 規則驅動批次脫敏（1 支）
| # | 函式簽章 | 規則 |
|---|---|---|
| 15 | `baibixin_mask_jsonb(doc jsonb, rules jsonb, secret_key text DEFAULT NULL) -> jsonb` | 遞迴走訪物件與陣列；物件鍵名命中 `rules` 時套用規則。非 `STRICT`，因此 `secret_key` 可省略或為 NULL（只有 `pseudonym` 規則需要金鑰） |

支援的規則名稱：`tw_id`、`tw_name`、`tw_phone`、`tw_address`（預設 district）、`tw_address:city`、`tw_address:district`、`tw_address:road`、`email`、`card`、`bank_account`、`tw_plate`、`tw_carrier`、`tw_tax_id`、`pseudonym`（預設前綴 `PSEUDO_`）、`pseudonym:<prefix>`、`generalize_num:<bucket>`、`redact`（整個值含物件／陣列換成 `"***"`）。

- 規則命中的值若是陣列，逐一套用到陣列元素；若是物件且規則不是 `redact`，則往內層依鍵名規則處理。
- 數字會先轉成文字再遮罩，結果以 JSON 字串回傳。
- JSON `null` 保持 `null`；未命中規則的鍵原樣保留。
- 未知規則名稱、`rules` 非物件、規則值非字串、`pseudonym` 缺少金鑰 → `22023`（寧可報錯也不靜默洩漏）。
- 巢狀深度上限 100 層。

## 3. 錯誤處理與 NULL 約定
- 除 `baibixin_mask_jsonb` 外皆為 `STRICT`：任一參數為 NULL 即回傳 NULL。
- `keep_level` 僅接受 `city`／`district`／`road`（不分大小寫，`22023`）。
- `granularity` 僅接受 `month`／`quarter`／`year`／`decade`（`22023`）。
- `bucket_size` 必須有限且 > 0；`scale` 必須有限且 ≥ 0；假名與加噪的 `secret_key` 不可為空字串（`22023`）。
- 所有錯誤訊息前綴為 `baibixin: `。

## 4. 安全注意事項
- 遮罩是「顯示用去識別化」，不是加密；`pseudonym` 的強度取決於 `secret_key` 的保密，金鑰不應寫死在可被一般角色讀取的 `VIEW` 定義中（建議以受限 schema 或應用層參數傳入）。
- 本套件不提供、也不產生任何有效的身分證或居留證號碼。
