# Go 生態系過濾器（go-filters）

## 概述

RTK 的 Go 生態系過濾器涵蓋三個核心子指令（test、build、vet）、golangci-lint 獨立指令、以及 `go tool golangci-lint` 攔截。所有過濾器透過 `runner::run_filtered` 或手動 `tracking::TimedExecution` 追蹤 token 節省量。

CLI 路由定義於 `src/main.rs` 中的 `Commands` enum 及 `GoCommands` sub-enum：
- `Commands::Go { GoCommands::Test }` → `go_cmd::run_test`
- `Commands::Go { GoCommands::Build }` → `go_cmd::run_build`
- `Commands::Go { GoCommands::Vet }` → `go_cmd::run_vet`
- `Commands::Go { GoCommands::Other }` → `go_cmd::run_other`（external_subcommand 捕獲）
- `Commands::GolangciLint { args }` → `golangci_cmd::run`

---

## 業務規則

### 規則：Go test 過濾

當使用者執行 `rtk go test` 時，過濾器應自動注入 `-json` 旗標（除非使用者已指定），啟用 NDJSON 串流格式。

#### 場景：全部通過

- 當所有測試通過時
- 則輸出 `Go test: {N} passed in {M} packages`

#### 場景：無測試

- 當沒有任何測試結果（pass=0, fail=0）時
- 則輸出 `Go test: No tests found`

#### 場景：有測試失敗

- 當有測試失敗時
- 則輸出摘要行 `Go test: {N} passed, {M} failed`（如有 skipped 則附加 `, {K} skipped`），後接 `in {P} packages`
- 按 package 分組顯示失敗測試，每個 package 標題格式：`{短名稱} ({N} passed, {M} failed)`
- 每個失敗測試顯示 `[FAIL] {test_name}` 及最多 5 行相關失敗行

#### 場景：建置失敗

- 當 NDJSON 事件包含 `build-fail` action 時
- 則在失敗測試之前優先顯示建置失敗的 package，標題格式：`{短名稱} [build failed]`
- 顯示建置錯誤行（跳過 `#` 開頭的 package 標題行）

#### 場景：失敗行選取策略

- 選取相關失敗行的優先順序：
  1. 檔案位置行（包含 `.go:` 後接數字）
  2. 失敗訊息行（包含 `panic:`、`error:`、`expected`、`got`、`want`、`assert`、`mismatch`、`unexpected`、`fatal`）
  3. 位置行後的下一行上下文
- 最多保留 5 行；若無相關行，則取第一個非空、非 RUN/FAIL/PASS 行

#### 場景：Package 名稱壓縮

- 長 package 路徑（如 `github.com/user/repo/pkg`）應只取最後一段（如 `pkg`）

---

### 規則：Go build 過濾

當使用者執行 `rtk go build` 時，過濾器只保留錯誤行。

#### 場景：建置成功

- 當無錯誤行時
- 則輸出 `Go build: Success`

#### 場景：建置失敗

- 當有錯誤行時
- 則輸出 `Go build: {N} errors`，後列出錯誤（最多 20 個，每個截斷至 120 字元）
- 超過 20 個則顯示 `... +{N} more errors`

#### 場景：錯誤行辨識

- 以下視為錯誤行：
  - 含 `.go:` 的行（編譯器錯誤）
  - 含 `go.mod:`、`go.work:`、`go.sum:` 的行（配置錯誤，但排除以 `go: ` 開頭的行）
  - 特定前綴：`undefined:`、`cannot use`、`cannot find package`、`no required module provides package`、`error:`、`go: go.mod file not found`、`go: cannot load module`、`go: build failed`、`no go files in` 等
  - 含特定片語：`import cycle not allowed`、`build constraints exclude all go files`、`function main is undeclared in the main package`
- 以下不視為錯誤行：
  - `go: downloading`、`go: finding`、`go: extracting` 開頭（下載行）
  - `#` 開頭（package 標題）

---

### 規則：Go vet 過濾

當使用者執行 `rtk go vet` 時，過濾器只保留含 `.go:` 的非空、非 `#` 開頭行。

#### 場景：無問題

- 當無符合條件的行時
- 則輸出 `Go vet: No issues found`

#### 場景：有問題

- 當有問題行時
- 則輸出 `Go vet: {N} issues`，後列出問題（最多 20 個，每個截斷至 120 字元）
- 超過 20 個則顯示 `... +{N} more issues`

---

### 規則：Go 其他子指令透傳

當使用者執行 `rtk go {unknown_subcommand}` 時，應直接透傳原始輸出並追蹤使用量（無過濾，0% 節省）。

#### 場景：go tool golangci-lint 攔截

- 當使用者執行 `rtk go tool golangci-lint [args]` 時
- 則不執行普通透傳，改為攔截並走 golangci-lint 過濾路徑
- 自動偵測 golangci-lint 版本（v1/v2），注入對應的 JSON 輸出旗標
- golangci-lint exit code 1 視為正常（有 lint 問題但非錯誤），映射為 exit 0

#### 場景：其他 go tool 透傳

- 當 `go tool` 後的工具名稱不是 `golangci-lint` 時
- 則直接透傳

---

### 規則：golangci-lint 獨立指令過濾

當使用者執行 `rtk golangci-lint` 時，過濾器自動偵測 major version 並注入 JSON 輸出旗標。

#### 場景：版本偵測

- 執行 `golangci-lint --version` 並解析輸出中的版本號
- v1 格式：`golangci-lint version 1.59.1`
- v2 格式：`golangci-lint has version 2.10.0 built with ...`
- 解析失敗時回退至 v1

#### 場景：v1 JSON 輸出旗標

- 當版本為 v1 時，注入 `run --out-format=json`

#### 場景：v2 JSON 輸出旗標

- 當版本為 v2 時，注入 `run --output.json.path stdout`
- v2 的 JSON 輸出在第一行，其餘為文字；解析時只取第一行

#### 場景：使用者已指定格式

- 當使用者已指定 `--out-format`/`--out-format=`/`--output.json.path`/`--output.json.path=` 時
- 則不注入格式旗標

#### 場景：無問題

- 當 JSON 解析結果的 Issues 陣列為空時
- 則輸出 `golangci-lint: No issues found`

#### 場景：有問題

- 則輸出摘要行 `golangci-lint: {N} issues in {M} files`
- 顯示「Top linters:」（依出現次數排序，最多 10 個 linter）
- 顯示「Top files:」（依問題數排序，最多 10 個檔案），每個檔案下列出最多 3 個 linter 及其問題數
- v2 限定：每個 linter-file 組顯示第一行原始碼（以 `→` 前綴，截斷至 80 字元，支援 Unicode 安全截斷）
- v1 不顯示原始碼行
- 超過 10 個檔案則顯示 `... +{N} more files`

#### 場景：JSON 解析失敗

- 當 JSON 解析失敗時，回退顯示截斷後的原始輸出

#### 場景：Exit code 處理

- golangci-lint exit 1（有 lint 問題）映射為 exit 0
- exit 2+（配置/建置錯誤）保持原樣

#### 場景：檔案路徑壓縮

- 辨識 Go 慣例目錄（`/pkg/`、`/cmd/`、`/internal/`）並縮短路徑

---

## 跨域依賴

| 依賴模組 | 用途 |
|----------|------|
| `core::runner::run_filtered` | 統一的指令執行、過濾、追蹤管線 |
| `core::runner::RunOptions` | stdout_only / with_tee 模式配置 |
| `core::tracking::TimedExecution` | go other / go tool golangci-lint 手動追蹤 |
| `core::utils::resolved_command` | 跨平台指令路徑解析 |
| `core::utils::truncate` | 長文字截斷 |
| `core::utils::exit_code_from_output` | 底層指令 exit code 提取 |
| `core::config::limits` | passthrough 最大字元數（golangci fallback） |
| `serde_json` | NDJSON 事件解析（go test）及 JSON 解析（golangci-lint） |
| `golangci_cmd::filter_golangci_json` | go tool golangci-lint 重用過濾邏輯 |
| `golangci_cmd::parse_major_version` | go tool golangci-lint 版本偵測 |

## 關鍵程式碼路徑

| 檔案 | 職責 |
|------|------|
| `src/cmds/go/go_cmd.rs` | Go test/build/vet 過濾器 + go tool 攔截 |
| `src/cmds/go/golangci_cmd.rs` | golangci-lint JSON 過濾器 + 版本偵測 |
| `src/cmds/go/mod.rs` | 模組 re-export（automod） |
| `src/main.rs` | Commands enum 路由（Go subcommands + GolangciLint） |

<!-- @trace
source: reverse-engineered from code
updated: 2026-04-08
code:
  - src/cmds/go/go_cmd.rs
  - src/cmds/go/golangci_cmd.rs
  - src/cmds/go/mod.rs
  - src/main.rs
-->
