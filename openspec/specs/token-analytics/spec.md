# Token 分析系統（Token Analytics）

## 概述

Token 分析系統負責追蹤、匯總與呈現 RTK 的 token 節省指標。涵蓋四個子模組：`gain`（節省統計報告）、`cc_economics`（Claude Code 花費 vs 節省的經濟分析）、`ccusage`（外部 ccusage 工具的資料擷取）、`session_cmd`（Claude Code session 採用率報告）。

## 業務規則

### BR-1：rtk gain 指令

- 當使用者執行 `rtk gain` 時，應從 SQLite 追蹤資料庫載入摘要統計
- 當資料庫無任何記錄時，則顯示「No tracking data yet.」提示
- 預設視圖（無時間旗標）應顯示：
  - KPI 摘要：總指令數、輸入 token、輸出 token、節省 token（含百分比）、總執行時間（含平均值）
  - 效率儀表條（Efficiency meter）：以 24 格寬的進度條呈現平均節省率
  - 按指令分類表（By Command）：排名、指令名稱、次數、節省量、平均百分比、平均時間、影響條
- 當提供 `--project` 旗標時，應以當前工作目錄的正規路徑作為範圍篩選查詢
- 當範圍為專案時，標題應顯示「(Project Scope)」；否則顯示「(Global Scope)」
- 當提供 `--graph` 旗標時，應在預設視圖下方追加最近 30 日的 ASCII 圖表
- 當提供 `--history` 旗標時，應顯示最近 10 筆指令記錄，含時間戳、層級圖示（>=70% 為 ▲、>=30% 為 ■、其餘 ●）、指令名稱、節省百分比與 token 數

### BR-2：時間維度細分

- 當提供 `--daily` 旗標時，應顯示每日統計表格
- 當提供 `--weekly` 旗標時，應顯示每週統計表格
- 當提供 `--monthly` 旗標時，應顯示每月統計表格
- 當提供 `--all` 旗標時，應同時顯示日、週、月三種表格
- 所有時間維度查詢應支援 `--project` 範圍篩選

### BR-3：匯出格式

- 當 `--format json` 時，應以 JSON 格式輸出摘要及所請求的時間維度資料
- 當 `--format csv` 時，應以 CSV 格式輸出，每個時間維度以 `# Daily Data` 等標題分隔
- JSON 匯出結構包含 `summary`（必填）及 `daily`、`weekly`、`monthly`（選填，依旗標決定）

### BR-4：配額估算

- 當提供 `--quota` 旗標時，應根據訂閱層級估算月配額影響
- 支援三種層級：`pro`（6M token）、`5x`（30M）、`20x`（120M）
- 應計算並顯示「Quota preserved」百分比
- 應附註說明此為啟發式估算，實際限制採用滾動 5 小時窗口

### BR-5：Hook 狀態警告

- 預設視圖完成後，應呼叫 `hook_check::status()` 檢查 hook 狀態
- 當 hook 缺失時，應在 stderr 輸出安裝提示（黃色）
- 當 hook 過時時，應在 stderr 輸出更新提示（黃色）

### BR-6：RTK_DISABLED 旁路偵測

- 預設視圖完成後，應掃描最近 7 天的 Claude Code session
- 當超過 10% 的 Bash 指令使用 `RTK_DISABLED=1` 前綴時，應在 stderr 顯示警告
- 此偵測為最佳努力（best-effort），任何錯誤應靜默處理

### BR-7：解析失敗報告

- 當提供 `--failures` 旗標時，應顯示解析失敗摘要
- 摘要包含：總失敗次數、恢復率、按頻率排名前 10 指令、最近 10 筆失敗記錄

### BR-8：TTY 感知顯示

- 所有顏色與粗體樣式應僅在 stdout 為終端時啟用
- 百分比色碼規則：>=70% 綠色粗體、>=40% 黃色粗體、<40% 紅色粗體
- 指令名稱以青色粗體呈現
- 影響條以青色呈現

### BR-9：cc-economics 指令

- 當使用者執行 `rtk cc-economics` 時，應合併 ccusage 花費資料與 RTK 節省資料
- 主要指標為「加權輸入 CPT」（weighted input CPT），使用 API 定價比率：output=5x、cache_create=1.25x、cache_read=0.1x
- 應支援 daily、weekly、monthly、all 四種時間粒度
- 合併邏輯：以日期/週/月為鍵，ccusage 與 RTK 資料進行外連結
- 週資料合併時，應將 RTK 的星期六週起始日轉換為 ISO 星期一（+2 天）
- 支援 json、csv、text 三種輸出格式
- 當 ccusage 不可用時，應優雅降級（只顯示 RTK 端資料）

### BR-10：ccusage 資料擷取

- 應優先使用 PATH 中的 `ccusage` 二進位檔
- 當二進位檔不存在時，應退回使用 `npx ccusage`
- 當兩者皆不可用時，應在 stderr 輸出安裝提示並回傳 `Ok(None)`（優雅降級）
- 支援三種粒度：Daily、Weekly、Monthly
- JSON 解析失敗時應回傳 `Err`（非預期失敗）
- `CcusageMetrics` 中 `cache_creation_tokens` 與 `cache_read_tokens` 欄位預設為 0

### BR-11：Session 採用率報告

- 當使用者執行 `rtk session` 時，應掃描最近 30 天的 Claude Code session（最多 10 個）
- 應篩除 subagent 檔案，僅統計頂層 session
- 對每個 session 統計：總指令數、RTK 覆蓋指令數、輸出 token 數
- 指令覆蓋判定：以 `rtk ` 開頭（顯式呼叫）或 `classify_command` 回傳 Supported（hook 改寫）
- 鏈式指令（`&&`、`;`、`||`）應拆分後逐一分類
- 應顯示表格含：Session ID（前 8 字）、日期、指令數、RTK 數、採用率、進度條、輸出量
- 應計算並顯示平均採用率

## 跨域依賴

| 依賴模組 | 用途 |
|----------|------|
| `core::tracking::Tracker` | SQLite 資料庫存取，提供 `get_summary_filtered`、`get_all_days_filtered`、`get_by_week_filtered`、`get_by_month_filtered`、`get_recent_filtered`、`get_parse_failure_summary` |
| `core::display_helpers` | `format_duration`、`print_period_table`（PeriodStats trait） |
| `core::utils` | `format_tokens`、`format_usd`、`format_cpt` |
| `hooks::hook_check` | `status()` — 檢查 hook 安裝狀態 |
| `discover::provider` | `ClaudeProvider`、`SessionProvider` — session JSONL 讀取 |
| `discover::registry` | `classify_command`、`split_command_chain`、`has_rtk_disabled_prefix` |

## 關鍵程式碼路徑

| 路徑 | 職責 |
|------|------|
| `src/analytics/gain.rs` | `rtk gain` 指令入口點，顯示邏輯、匯出邏輯、TTY 感知樣式 |
| `src/analytics/cc_economics.rs` | `rtk cc-economics` 指令，花費與節省合併、加權 CPT 計算 |
| `src/analytics/ccusage.rs` | ccusage 子程序呼叫、JSON 解析、三種粒度支援 |
| `src/analytics/session_cmd.rs` | `rtk session` 指令，JSONL 解析、採用率計算、鏈式指令拆分 |
