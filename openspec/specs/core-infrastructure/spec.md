# 核心基礎設施（Core Infrastructure）

## 概述

核心基礎設施提供 RTK 所有指令模組共用的底層能力：SQLite token 追蹤（tracking）、設定檔管理（config）、原始輸出復原（tee）、文字處理工具（utils）、語言感知程式碼過濾（filter）、TOML DSL 過濾引擎（toml_filter）、以及終端格式化輔助（display_helpers）。

## 業務規則

### BR-1：SQLite Token 追蹤（tracking）

- 資料庫位置遵循平台慣例：Linux `~/.local/share/rtk/tracking.db`、macOS `~/Library/Application Support/rtk/tracking.db`、Windows `%APPDATA%\rtk\tracking.db`
- 資料庫路徑可透過 `RTK_DB_PATH` 環境變數覆蓋
- 連線時應啟用 WAL 模式與 5 秒 busy_timeout（支援多 Claude Code 實例並行存取）
- WAL 啟用失敗時應靜默忽略（NFS/唯讀檔案系統）
- `commands` 表結構：id、timestamp、original_cmd、rtk_cmd、project_path、input_tokens、output_tokens、saved_tokens、savings_pct、exec_time_ms
- `parse_failures` 表結構：id、timestamp、raw_command、error_message、fallback_succeeded
- 應建立 `idx_timestamp` 與 `idx_project_path_timestamp` 索引
- 每次寫入後應自動清理超過 90 天（DEFAULT_HISTORY_DAYS）的記錄
- `record()` 應自動計算 saved（input - output，飽和減法）與百分比
- `record()` 應自動記錄當前工作目錄的正規路徑為 project_path
- 遷移策略：使用 `ALTER TABLE ADD COLUMN` 並忽略錯誤（冪等）

### BR-2：專案範圍查詢

- 所有 `_filtered` 查詢方法應接受 `Option<&str>` 的 project_path 參數
- 當 project_path 為 Some 時，應使用 GLOB 匹配（精確匹配或以路徑前綴匹配子目錄）
- 使用 GLOB 而非 LIKE 以避免路徑中 `_` 和 `%` 被當作萬用字元
- 支援的查詢：`get_summary_filtered`、`get_all_days_filtered`、`get_by_week_filtered`、`get_by_month_filtered`、`get_recent_filtered`

### BR-3：計時執行

- `TimedExecution::start()` 建立計時器，記錄 `Instant::now()`
- `timer.track()` 自動計算經過毫秒數並呼叫 `Tracker::record()`
- 計時精度為毫秒

### BR-4：設定檔管理（config）

- 設定檔位於 `~/.config/rtk/config.toml`（或平台對應 config_dir）
- 當設定檔不存在時，應回傳預設值（不報錯）
- 設定結構 `Config` 包含六個區段：
  - `tracking`：enabled（預設 true）、history_days（預設 90）、database_path（選填覆蓋）
  - `display`：colors（預設 true）、emoji（預設 true）、max_width（預設 120）
  - `filters`：ignore_dirs（預設 .git/node_modules/target 等 6 項）、ignore_files（預設 *.lock/*.min.js/*.min.css）
  - `tee`：TeeConfig（見 BR-5）
  - `hooks`：exclude_commands（預設空陣列）— 排除自動改寫的指令清單
  - `limits`：grep_max_results（200）、grep_max_per_file（25）、status_max_files（15）、status_max_untracked（10）、passthrough_max_chars（2000）
- `limits()` 輔助函式提供安全的預設值存取（config 載入失敗時回傳預設值）
- `show_config()` 顯示設定檔路徑與內容（或預設值）
- `Config::create_default()` 建立預設設定檔

### BR-5：原始輸出復原（tee）

- 當過濾器截斷輸出時，tee 系統將未過濾的原始輸出寫入磁碟以供事後檢視
- TeeMode 三種模式：
  - `Failures`（預設）：僅在指令 exit code 非 0 時寫入
  - `Always`：無論成敗皆寫入
  - `Never`：完全停用
- 輸出小於 500 bytes（MIN_TEE_SIZE）時應跳過
- `RTK_TEE=0` 環境變數可完全停用 tee
- `RTK_TEE_DIR` 環境變數可覆蓋 tee 目錄
- 預設 tee 目錄：`~/.local/share/rtk/tee/`
- 檔案命名格式：`{epoch}_{sanitized_slug}.log`
- slug 清理：非字母數字/底線/連字號替換為底線，截斷至 40 字元
- 檔案大小上限預設 1MB（`max_file_size`），超過時截斷並附註 `--- truncated at N bytes ---`
- 檔案數量上限預設 20（`max_files`），超過時刪除最舊的 .log 檔案
- `tee_and_hint()` 回傳提示字串格式 `[full output: ~/path/to/file.log]`（home 目錄以 `~` 縮寫）
- `force_tee_hint()` 忽略 exit code 強制寫入（用於過濾器截斷場景，如 AWS 過濾器）

### BR-6：共用工具（utils）

- `strip_ansi(text)`：使用 lazy_static regex 移除 ANSI 逸出碼
- `truncate(s, max_len)`：Unicode 安全截斷，超出長度時附加 `...`，max_len < 3 時回傳 `...`
- `format_tokens(n)`：>=1M 顯示為 `X.YM`、>=1K 顯示為 `X.YK`、否則原值
- `format_usd(amount)`：>=0.01 時兩位小數、<0.01 時四位小數、非有限數回傳 `$0.00`
- `format_cpt(cpt)`：轉換為 $/MTok 格式（乘以 1M）
- `join_with_overflow(items, total, max, label)`：以換行連結項目，超出時附加 `... +N more {label}`
- `truncate_iso_date(date)`：截取 ISO 8601 日期的前 10 字元
- `ok_confirmation(action, detail)`：格式化確認訊息 `ok {action} {detail}`
- `exit_code_from_output(output, label)`：提取 exit code，Unix 上信號終止回傳 128 + signal
- `exit_code_from_status(status, label)`：同上，針對 ExitStatus
- `fallback_tail(output, label, n)`：回傳最後 n 行並在 stderr 記錄診斷訊息
- `resolved_command(name)`：使用 `which` crate 解析二進位完整路徑，支援 Windows PATHEXT（.CMD/.BAT/.PS1）
- `resolve_binary(name)`：回傳 Result<PathBuf>，失敗時含上下文錯誤
- `tool_exists(name)`：PATHEXT 感知的工具存在性檢查
- `package_manager_exec(tool)`：偵測 pnpm/yarn/npm 並建構對應 exec 指令
- `detect_package_manager()`：依 lockfile 偵測（pnpm-lock.yaml → pnpm、yarn.lock → yarn、預設 npm）
- `ruby_exec(tool)`：當 Gemfile 存在時使用 `bundle exec`
- `shorten_arn(arn)`：AWS ARN 縮寫，提取最後一段名稱
- `human_bytes(bytes)`：人類可讀的位元組格式（B/KB/MB/GB/TB）

### BR-7：語言感知程式碼過濾（filter）

- 三個過濾等級：None、Minimal、Aggressive
- 支援 12 種語言識別（透過副檔名）：Rust、Python、JavaScript、TypeScript、Go、C、Cpp、Java、Ruby、Shell、Data、Unknown
- Data 類型（JSON/YAML/TOML/XML/CSV/MD/lock 等）不應進行註解剝除
- 每種語言定義 CommentPatterns：line（單行）、block_start/block_end（區塊）、doc_line（文件註解）、doc_block_start（文件區塊）
- MinimalFilter 行為：
  - 移除區塊註解（除文件區塊外）
  - 保留 Python docstring
  - 移除單行註解（保留文件註解如 `///`）
  - 壓縮連續空行至最多 2 行
- AggressiveFilter 行為：
  - 先執行 MinimalFilter
  - Data 語言不進行進一步過濾
  - 保留：imports、函式/結構/類別簽名、const/static/let 宣告
  - 追蹤大括號深度，僅保留開閉括號行
- `smart_truncate(content, max_lines, lang)`：保留前 max_lines/2 行，再保留重要結構元素（簽名、imports、pub/export）

### BR-8：TOML DSL 過濾引擎（toml_filter）

- TOML 過濾器載入優先順序：
  1. `.rtk/filters.toml`（專案本地，需經信任閘門）
  2. `~/.config/rtk/filters.toml`（使用者全域）
  3. 編譯時嵌入的內建過濾器（`src/filters/*.toml` 由 build.rs 串接）
  4. 無匹配 → 透通（由呼叫端處理）
- `RTK_NO_TOML=1` 環境變數可完全略過 TOML 引擎
- `RTK_TOML_DEBUG=1` 環境變數在 stderr 輸出匹配資訊
- TOML schema 版本必須為 1
- 專案本地過濾器的信任閘門：
  - Trusted 或 EnvOverride → 載入
  - Untrusted → 跳過並在 stderr 警告
  - ContentChanged → 跳過並在 stderr 警告需重新信任
- 8 階段過濾管線（依序執行）：
  1. `strip_ansi`：移除 ANSI 逸出碼
  2. `replace`：逐行 regex 替換，規則鏈式串接，支援反向引用
  3. `match_output`：全文匹配短路，第一條匹配規則生效；`unless` 條件可阻止短路
  4. `strip_lines_matching` / `keep_lines_matching`：互斥，使用 RegexSet
  5. `truncate_lines_at`：每行截斷至 N 字元
  6. `head_lines` / `tail_lines`：保留前/後 N 行，超出時插入省略提示
  7. `max_lines`：絕對行數上限
  8. `on_empty`：結果為空時的替代訊息
- 影子警告：當 match_command 匹配到已由 Rust 模組處理的指令時，應在 stderr 警告

### BR-9：內聯測試

- TOML 過濾器支援 `[[tests.<filter-name>]]` 區段定義內聯測試
- 每個測試包含 name、input、expected
- `run_filter_tests()` 載入所有 TOML 來源並執行測試
- 支援 `--require-all` 旗標：若有過濾器無測試則報錯
- `rtk verify` 指令呼叫此功能

### BR-10：單例載入

- `TomlFilterRegistry` 透過 `lazy_static!` 單例載入（一次性成本）
- 解析錯誤發出 stderr 警告但不 panic — 壞檔案靜默忽略

### BR-11：終端格式化輔助（display_helpers）

- `format_duration(ms)`：<1s 顯示 `Nms`、<60s 顯示 `N.Ns`、>=60s 顯示 `NmNs`
- `PeriodStats` trait 統一日/週/月統計的表格呈現
- `print_period_table()` 泛型函式：列印表頭、資料行、合計行
- DayStats 實作：圖示 `D`、標籤 `Daily`、期間寬度 12
- WeekStats 實作：圖示 `W`、標籤 `Weekly`、期間格式 `MM-DD → MM-DD`、期間寬度 22
- MonthStats 實作：圖示 `M`、標籤 `Monthly`、期間寬度 10
- 空資料時顯示 `No {label} data available.`
- 合計行計算總 token、加權平均百分比、平均時間

## 跨域依賴

| 依賴模組 | 用途 |
|----------|------|
| `hooks::trust` | `check_trust()` — TOML 過濾器載入時的信任閘門 |
| `core::constants` | RTK_DATA_DIR、HISTORY_DB、DEFAULT_HISTORY_DAYS、CONFIG_TOML、FILTERS_TOML |
| 外部 crate `rusqlite` | SQLite 資料庫存取 |
| 外部 crate `chrono` | 時間戳處理與過期清理 |
| 外部 crate `which` | 跨平台二進位路徑解析（PATHEXT 支援） |
| 外部 crate `sha2` | SHA-256 hash（信任系統使用） |
| 外部 crate `regex` | 所有文字處理的正規表示式 |
| 外部 crate `serde`/`toml` | 設定檔與 TOML 過濾器解析 |

## 關鍵程式碼路徑

| 路徑 | 職責 |
|------|------|
| `src/core/tracking.rs` | SQLite 追蹤器：資料庫初始化、遷移、記錄、專案範圍查詢、彙總統計 |
| `src/core/config.rs` | `Config` 結構與 TOML 載入/儲存、各區段預設值 |
| `src/core/tee.rs` | 原始輸出復原：條件寫入、檔案輪替、大小截斷、提示格式化 |
| `src/core/utils.rs` | 共用工具函式：strip_ansi、truncate、format_*、resolved_command、exit_code_from_* |
| `src/core/filter.rs` | 語言感知過濾：Language 枚舉、FilterLevel、MinimalFilter、AggressiveFilter、smart_truncate |
| `src/core/toml_filter.rs` | TOML DSL 引擎：優先順序載入、8 階段管線、RegexSet 編譯、單例登錄、內聯測試 |
| `src/core/display_helpers.rs` | PeriodStats trait 與泛型表格列印、format_duration |
