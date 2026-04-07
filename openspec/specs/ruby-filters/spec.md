# Ruby 生態系過濾器（ruby-filters）

## 概述

RTK 的 Ruby 生態系過濾器涵蓋三個工具：rake/rails test（Minitest）、RSpec（BDD 測試）、RuboCop（linter）。所有指令透過 `ruby_exec()` 啟動，此 helper 會自動偵測 `bundle exec` 的需要。所有過濾器透過 `runner::run_filtered` 追蹤 token 節省量。

CLI 路由定義於 `src/main.rs` 中的 `Commands` enum：
- `Commands::Rake { args }` → `rake_cmd::run`
- `Commands::Rspec { args }` → `rspec_cmd::run`
- `Commands::Rubocop { args }` → `rubocop_cmd::run`

---

## 業務規則

### 規則：Rake/Rails test（Minitest）過濾

當使用者執行 `rtk rake test` 時，過濾器應智慧選擇執行器（rake 或 rails）。

#### 場景：執行器選擇 — 預設使用 rake

- 當引數不含 `test` 子指令、或 `test` 後無位置引數、或只有旗標/`KEY=VALUE` 引數時
- 則使用 `rake` 執行

#### 場景：執行器選擇 — 切換至 rails

- 當 `test` 子指令後有位置引數且看起來像測試路徑（`.rb` 結尾、`test/`/`spec/` 開頭、含 `_test.rb`/`_spec.rb`、或含行號語法 `file.rb:15`）時
- 則切換至 `rails test` 執行（因 rake test 不支援多檔案位置引數）

#### 場景：非 test 子指令

- 當引數不以 `test` 開頭時（如 `db:migrate`）
- 則使用 `rake` 透傳

#### 場景：全部通過

- 當 Minitest 摘要行顯示 0 failures, 0 errors 時
- 則輸出 `ok rake test: {N} runs, 0 failures`（如有 skips 則附加 `, {K} skips`）

#### 場景：無測試

- 當無摘要行且輸出為空時
- 則輸出 `rake test: no tests ran`

#### 場景：有失敗

- 當有 failure 或 error 時
- 則輸出摘要行 `rake test: {N} runs, {M} failures, {K} errors`（如有 skips 則附加）
- 顯示最多 10 個失敗項目，每個顯示標題及最多 4 行上下文（截斷至 120 字元）
- 超過 10 個則顯示 `... +{N} more failures`

#### 場景：狀態機解析

- 使用四階段狀態機：`Header` → `Running` → `Failures` → `Summary`
- 支援標準 Minitest 格式（`# Running:`）和 minitest-reporters 格式（`Started with run options`）
- 摘要行支援 `runs`/`tests` 兩種關鍵字
- 輸入先經 `strip_ansi` 清除 ANSI 碼
- Failure 標題以正則 `^\d+\)\s+(Failure|Error):$` 辨識（lazy_static）

---

### 規則：RSpec 過濾

當使用者執行 `rtk rspec` 時，過濾器應注入 `--format json`（除非使用者已指定 `--format`/`-f`）。

#### 場景：JSON 模式 — 全部通過

- 當 JSON 解析成功且 failure_count 為 0 時
- 則輸出 `✓ RSpec: {N} passed ({T}s)`（如有 pending 則附加 `, {K} pending`）

#### 場景：JSON 模式 — 無範例

- 當 example_count 為 0 且無 errors_outside_of_examples 時
- 則輸出 `RSpec: No examples found`

#### 場景：JSON 模式 — 範例外錯誤

- 當 example_count 為 0 但有 errors_outside_of_examples 時
- 則輸出 `RSpec: {N} errors outside of examples ({T}s)`

#### 場景：JSON 模式 — 有失敗

- 當有測試失敗時
- 則輸出摘要行 `RSpec: {N} passed, {M} failed`（如有 pending 則附加 `, {K} pending`），後接 `({T}s)`
- 顯示最多 5 個失敗項目，每個格式：
  - `{i}. ❌ {full_description}`
  - `   {file_path}:{line_number}`
  - `   {短 exception class}: {message 第一行}` (截斷至 120 字元)
  - 第一個非 gem/rspec 內部的 backtrace 行（截斷至 120 字元）
- 超過 5 個則顯示 `... +{N} more failures`

#### 場景：JSON 解析失敗回退

- 當第一次 JSON 解析失敗時，先執行雜訊清除再重試
- 仍失敗則回退至文字解析模式

#### 場景：雜訊清除

- 使用 `lazy_static` 正則清除以下雜訊：
  - Spring preloader 訊息
  - SimpleCov coverage 區塊（從偵測到空行結束）
  - `DEPRECATION WARNING:` 行
  - `Finished in {N}` 計時行
  - Capybara screenshot 詳情（只保留路徑，格式 `[screenshot: {path}]`）

#### 場景：文字回退解析

- 使用四階段狀態機：`Header` → `Failures` → `FailedExamples` → `Summary`
- 過濾 gem 內部 backtrace 行（含 `/gems/`、`lib/rspec`、`lib/ruby/`、`vendor/bundle`）
- 壓縮失敗區塊：提取 spec 檔案位置（`# ./spec/` 或 `# ./test/`）及關鍵行
- 最終回退：最後 5 行（`fallback_tail`）

---

### 規則：RuboCop 過濾

當使用者執行 `rtk rubocop` 時，過濾器應注入 `--format json`（除非使用者已指定 `--format`/`-f` 或正在使用 autocorrect 模式 `-a`/`-A`/`--auto-correct`/`--auto-correct-all`）。

#### 場景：JSON 模式 — 無違規

- 當 offense_count 為 0 時
- 則輸出 `ok ✓ rubocop ({N} files)`

#### 場景：JSON 模式 — 空輸出

- 當輸出為空時
- 則輸出 `RuboCop: No output`

#### 場景：JSON 模式 — 有違規

- 則輸出摘要行 `rubocop: {N} offenses ({M} files)`
- 檔案按最嚴重等級排序（fatal/error > warning > convention/refactor/info），同等級按路徑字母序
- 最多顯示 10 個檔案，每個檔案內的違規按嚴重度再按行號排序
- 每個檔案最多顯示 5 個違規，格式 `:{行號} {CopName} — {message 第一行}`
- 超過 5 個違規則顯示 `... +{N} more`
- 超過 10 個檔案則顯示 `... +{N} more files`
- 當有可修正的違規時，顯示 `({N} correctable, run rubocop -A)`

#### 場景：JSON 解析失敗回退

- 當 JSON 解析失敗時，記錄警告至 stderr 並使用 `fallback_tail` 顯示最後 5 行

#### 場景：文字回退模式（autocorrect 或使用者指定格式）

- 偵測 Ruby/Bundler 錯誤（`cannot load such file`、`Bundler::GemNotFound`、`Gem::MissingSpecError`、`rubocop: command not found`、`rubocop: No such file`）並優先顯示（最多 20 行）
- autocorrect 摘要：偵測含 `inspected` 且 `autocorrected` 的行，輸出 `ok ✓ rubocop -A ({N} files, {M} autocorrected)`
- 無違規摘要：偵測 `no offenses`，輸出 `ok ✓ rubocop ({N} files)`
- 有違規摘要：原樣顯示摘要行
- 最終回退：最後 5 行

#### 場景：檔案路徑壓縮

- 辨識 Rails 慣例目錄：`app/models/`、`app/controllers/`、`app/views/`、`app/helpers/`、`app/services/`、`app/jobs/`、`app/mailers/`、`lib/`、`spec/`、`test/`、`config/`
- 取從慣例目錄開始的相對路徑

---

## 跨域依賴

| 依賴模組 | 用途 |
|----------|------|
| `core::runner::run_filtered` | 統一的指令執行、過濾、追蹤管線 |
| `core::runner::RunOptions` | stdout_only / with_tee 模式配置 |
| `core::utils::ruby_exec` | Ruby 工具啟動（自動偵測 `bundle exec`） |
| `core::utils::strip_ansi` | ANSI 色碼清除（rake） |
| `core::utils::truncate` | 長文字截斷 |
| `core::utils::fallback_tail` | 最後 N 行回退輸出 |
| `core::utils::count_tokens` | 測試中的 token 計數（驗證節省率） |
| `serde_json` | JSON 解析（rspec、rubocop） |
| `regex` + `lazy_static` | Minitest failure header 正則、RSpec 雜訊正則 |

## 關鍵程式碼路徑

| 檔案 | 職責 |
|------|------|
| `src/cmds/ruby/rake_cmd.rs` | Minitest 狀態機過濾器 + rake/rails 執行器選擇 |
| `src/cmds/ruby/rspec_cmd.rs` | RSpec JSON 過濾器 + 文字回退 + 雜訊清除 |
| `src/cmds/ruby/rubocop_cmd.rs` | RuboCop JSON 過濾器 + 文字回退 + 嚴重度排序 |
| `src/cmds/ruby/mod.rs` | 模組 re-export（automod） |
| `src/main.rs` | Commands enum 路由（Rake/Rspec/Rubocop） |

<!-- @trace
source: reverse-engineered from code
updated: 2026-04-08
code:
  - src/cmds/ruby/rake_cmd.rs
  - src/cmds/ruby/rspec_cmd.rs
  - src/cmds/ruby/rubocop_cmd.rs
  - src/cmds/ruby/mod.rs
  - src/main.rs
-->
