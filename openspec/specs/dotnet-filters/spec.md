# .NET 過濾器（dotnet-filters）

## 概述

RTK 的 .NET CLI 過濾器，負責攔截 `rtk dotnet build|test|restore|format` 指令，透過解析 MSBuild 二進位日誌（binlog）、TRX 測試報告、以及 JSON 格式報告，將冗長的 .NET CLI 輸出壓縮為精簡的結構化摘要。支援 binlog 解析、TRX 多檔聚合、敏感環境變數遮蔽、以及 Microsoft Testing Platform（MTP）測試執行器自動偵測。未明確支援的子指令透過 passthrough 機制直接轉發。

## 業務規則

### 規則：指令路由

`rtk dotnet <subcommand> [args]` 應根據子指令路由至對應過濾器。`build`、`test`、`restore` 使用 binlog 增強過濾，`format` 使用 JSON 報告過濾，其餘子指令以 passthrough 模式直接執行。所有子指令皆設定 `DOTNET_CLI_UI_LANGUAGE=en-US` 環境變數以確保英文輸出。

#### 場景：build 子指令

- **當**使用者執行 `rtk dotnet build`
- **則** RTK 自動注入 `-bl:<temp>.binlog` 與 `-v:minimal` 與 `-nologo` 參數，執行 `dotnet build`，解析 binlog 與文字輸出，顯示精簡建置摘要

#### 場景：test 子指令

- **當**使用者執行 `rtk dotnet test`
- **則** RTK 注入 TRX 日誌器與結果目錄（或 `--report-trx`），執行 `dotnet test`，從 binlog、主控台文字、TRX 檔案三個來源合併測試結果，顯示精簡摘要

#### 場景：restore 子指令

- **當**使用者執行 `rtk dotnet restore`
- **則** RTK 注入 binlog 參數，解析還原結果，顯示精簡還原摘要

#### 場景：format 子指令

- **當**使用者執行 `rtk dotnet format`
- **則** RTK 自動注入 `--verify-no-changes` 與 `--report <temp>.json` 參數，解析 JSON 報告，顯示精簡格式化摘要

#### 場景：未知子指令 passthrough

- **當**使用者執行 `rtk dotnet publish` 或其他未列出的子指令
- **則** RTK 以 passthrough 模式直接執行 `dotnet publish`，輸出不經過濾，但仍追蹤 token 使用量

<!-- @trace
source: reverse-engineered
updated: 2026-04-08
code:
  - src/main.rs
  - src/cmds/dotnet/dotnet_cmd.rs
  - src/cmds/dotnet/mod.rs
-->

---
### 規則：Binlog 解析（build / test / restore）

`build`、`test`、`restore` 子指令應自動注入暫存 binlog 路徑（`-bl:<temp>.binlog`），執行完畢後解析 binlog 二進位格式以擷取結構化資訊。binlog 解析器應支援 MSBuild 二進位日誌格式版本 18 以上（GZip 壓縮），擷取 build started/finished 事件（含時間戳）、project started/finished 事件（含專案檔路徑）、error/warning 記錄（含 code、file、line、column、message）、以及 message 記錄。若使用者已提供 `-bl` 參數，則不再注入額外的 binlog 路徑。

#### 場景：binlog 建置摘要

- **當** `dotnet build` 成功且 binlog 包含 2 個專案、0 錯誤、3 警告
- **則**過濾後輸出為 `ok dotnet build: 2 projects, 0 errors, 3 warnings (<duration>)`

#### 場景：binlog 格式不支援

- **當** binlog 檔案的格式版本低於 18
- **則**解析器回報錯誤，RTK 回退至文字解析

#### 場景：使用者自訂 binlog 路徑

- **當**使用者執行 `rtk dotnet build -bl:my.binlog`
- **則** RTK 不注入額外的 `-bl` 參數，使用使用者指定的路徑

<!-- @trace
source: reverse-engineered
updated: 2026-04-08
code:
  - src/cmds/dotnet/binlog.rs
  - src/cmds/dotnet/dotnet_cmd.rs
-->

---
### 規則：雙來源合併策略

對於 build、test、restore 子指令，RTK 應同時從 binlog 與原始文字輸出兩個來源解析結果，並以合併策略產出最終摘要。合併時，binlog 來源為優先；當 binlog 來源缺少某項資料（如 errors 為空、project_count 為 0、duration_text 為 None）時，則以文字解析結果回填。對於 errors/warnings 的品質選擇，解析器應比較兩個來源的品質分數，品質分數基於：是否有檔案路徑（+4）、是否有有效的診斷碼（+2）、是否有行號/列號（各 +1）、以及訊息是否非空且非預設值（+1）。

#### 場景：binlog 有完整資訊

- **當** binlog 提供完整的 errors、warnings 與 duration
- **則**使用 binlog 來源的資料

#### 場景：binlog 缺少 errors 但文字有

- **當** binlog 的 errors 為空但文字解析擷取到 2 個 errors
- **則**最終摘要使用文字解析的 errors

<!-- @trace
source: reverse-engineered
updated: 2026-04-08
code:
  - src/cmds/dotnet/binlog.rs
  - src/cmds/dotnet/dotnet_cmd.rs
-->

---
### 規則：TRX 測試報告解析（test）

`test` 子指令除了 binlog 與文字解析外，還應解析 TRX（Visual Studio 測試結果 XML）檔案作為第三資料來源。RTK 應自動注入 TRX 日誌器（`--logger trx --results-directory <temp>`），或在 MTP 模式下注入 `--report-trx`。若使用者已提供 `--logger trx` 或 `--results-directory`，則不再注入。TRX 解析器應擷取 `<Counters>` 中的 total、passed、failed 計數，`<Times>` 中的 start/finish 時間戳以計算持續時間，以及 `<UnitTestResult outcome="Failed">` 中的測試名稱、ErrorInfo 的 Message 與 StackTrace（最多 3 行）。

#### 場景：TRX 與 binlog 合併

- **當** TRX 報告包含 42 個測試（40 passed、2 failed）且 binlog 僅有 0 個測試
- **則**最終摘要使用 TRX 的計數

#### 場景：多個 TRX 檔案聚合

- **當**結果目錄中包含 2 個 TRX 檔案（分別為 10 個與 20 個測試）
- **則**聚合摘要顯示 30 個測試，持續時間取最早 start 到最晚 finish 的壁鐘時間

#### 場景：TRX 的失敗測試詳情

- **當** TRX 中有一筆 `outcome="Failed"` 的 `UnitTestResult`
- **則**擷取其 `testName`、ErrorInfo 的 `Message`、以及 `StackTrace`（最多 3 行）

#### 場景：僅處理新鮮 TRX

- **當**結果目錄包含指令啟動前修改的舊 TRX 檔案
- **則**該舊檔案被忽略，僅解析指令啟動後產生的 TRX

<!-- @trace
source: reverse-engineered
updated: 2026-04-08
code:
  - src/cmds/dotnet/dotnet_trx.rs
  - src/cmds/dotnet/dotnet_cmd.rs
-->

---
### 規則：MTP 測試執行器偵測

`test` 子指令應自動偵測目標專案使用的測試執行器模式，以決定 TRX 注入策略。偵測優先順序為：(1) `global.json` 中的 `test.runner = "Microsoft.Testing.Platform"` 則為 MtpNative 模式、(2) 專案檔或 `Directory.Build.props` 中的 `UseMicrosoftTestingPlatformRunner`、`UseTestingPlatformRunner`、或 `TestingPlatformDotnetTestSupport` 設為 `true` 則為 MtpVsTestBridge 模式、(3) 否則為 Classic 模式。

#### 場景：Classic 模式

- **當**未偵測到 MTP 屬性
- **則**注入 `--logger trx --results-directory <temp>` 與 `-nologo`

#### 場景：MtpNative 模式

- **當** `global.json` 設定 `test.runner = "Microsoft.Testing.Platform"`
- **則**注入 `--report-trx`，不注入 `--logger trx`，不注入 `-nologo`

#### 場景：MtpVsTestBridge 模式

- **當**專案檔包含 `<UseMicrosoftTestingPlatformRunner>true</UseMicrosoftTestingPlatformRunner>`
- **則**在 `--` 分隔符後注入 `--report-trx`，若無 `--` 分隔符則追加 `-- --report-trx`

#### 場景：Directory.Build.props 偵測

- **當**最近的 `Directory.Build.props` 包含 `<TestingPlatformDotnetTestSupport>true</TestingPlatformDotnetTestSupport>`
- **則**使用 MtpVsTestBridge 模式

<!-- @trace
source: reverse-engineered
updated: 2026-04-08
code:
  - src/cmds/dotnet/dotnet_cmd.rs
-->

---
### 規則：Format 報告解析

`format` 子指令應自動注入 `--verify-no-changes` 與 `--report <temp>.json` 參數（除非使用者已提供）。若使用者傳入 `--write`，則不注入 `--verify-no-changes`（寫入模式）。JSON 報告格式為陣列，每個元素包含 `FilePath` 與 `FileChanges`（含 `LineNumber`、`CharNumber`、`DiagnosticId`、`FormatDescription`）。

#### 場景：格式全部正確

- **當**所有檔案已正確格式化（FileChanges 為空）
- **則**輸出為 `ok dotnet format: N files formatted correctly`

#### 場景：有需要格式化的檔案（check 模式）

- **當** 2 個檔案有格式問題，1 個已正確
- **則**輸出標題 `Format: 2 files need formatting`，列出每個檔案的首個變更位置（行、列、規則），最多顯示 20 個檔案

#### 場景：寫入模式

- **當**使用者傳入 `--write`
- **則**輸出為 `ok dotnet format: formatted N files (M already formatted)`

#### 場景：使用者自訂 report 路徑

- **當**使用者傳入 `--report my-report.json`
- **則** RTK 不注入額外的 `--report` 參數，使用使用者指定的路徑

<!-- @trace
source: reverse-engineered
updated: 2026-04-08
code:
  - src/cmds/dotnet/dotnet_cmd.rs
  - src/cmds/dotnet/dotnet_format_report.rs
-->

---
### 規則：建置輸出格式

build 子指令的過濾輸出格式為一行摘要後接可選的 errors 與 warnings 區段。摘要行格式為 `{ok|fail} dotnet build: {N} projects, {E} errors, {W} warnings ({duration})`。errors 區段最多顯示 20 筆，每筆格式為 `  {file}({line},{col}) error {code}: {message}`（訊息截斷至 180 字元）。warnings 區段最多顯示 10 筆。

#### 場景：成功無警告

- **當**建置成功、1 個專案、0 錯誤、0 警告
- **則**輸出 `ok dotnet build: 1 projects, 0 errors, 0 warnings (00:00:02.50)`

#### 場景：失敗含超量錯誤

- **當**建置失敗，含 25 個錯誤
- **則**輸出摘要行後顯示前 20 個錯誤，接著 `... +5 more errors`

<!-- @trace
source: reverse-engineered
updated: 2026-04-08
code:
  - src/cmds/dotnet/dotnet_cmd.rs
-->

---
### 規則：測試輸出格式

test 子指令的過濾輸出格式依結果而異。全數通過時為 `ok dotnet test: {N} tests passed, {W} warnings in {P} projects ({duration})`。有失敗時為 `fail dotnet test: {passed} passed, {failed} failed, {skipped} skipped, {W} warnings in {P} projects ({duration})`，後接 `Failed Tests:` 區段，最多 15 筆失敗測試（含名稱、訊息截斷至 320 字元、堆疊追蹤最多 3 行）。

#### 場景：全數通過

- **當** 42 個測試全部通過
- **則**輸出 `ok dotnet test: 42 tests passed, 0 warnings in 1 projects (<duration>)`

#### 場景：有失敗

- **當** 40 passed、2 failed、含失敗詳情
- **則**輸出摘要行 + `Failed Tests:` 區段列出每個失敗測試的名稱與詳情

#### 場景：超量失敗截斷

- **當**有 20 個失敗測試
- **則**顯示前 15 個後接 `... +5 more failed tests`

<!-- @trace
source: reverse-engineered
updated: 2026-04-08
code:
  - src/cmds/dotnet/dotnet_cmd.rs
-->

---
### 規則：還原輸出格式

restore 子指令的過濾輸出格式為 `{ok|fail} dotnet restore: {N} projects, {E} errors, {W} warnings ({duration})`，後接可選的 errors 區段（最多 20 筆）與 warnings 區段（最多 10 筆）。

#### 場景：還原成功

- **當**還原成功、3 個專案
- **則**輸出 `ok dotnet restore: 3 projects, 0 errors, 0 warnings (<duration>)`

<!-- @trace
source: reverse-engineered
updated: 2026-04-08
code:
  - src/cmds/dotnet/dotnet_cmd.rs
-->

---
### 規則：敏感環境變數遮蔽

所有文字解析路徑應遮蔽敏感環境變數的值。遮蔽對象包含：PATH、HOME、USERPROFILE、USERNAME、USER、APPDATA、LOCALAPPDATA、TEMP、TMP、SSH_AUTH_SOCK、GH_TOKEN、GITHUB_TOKEN、NUGET_API_KEY、AZURE_DEVOPS_TOKEN、AWS_ACCESS_KEY_ID、AWS_SECRET_ACCESS_KEY、PASSWORD、CONNECTION_STRING、DATABASE_URL 等共 30 項。遮蔽格式為將值替換為 `[REDACTED]`。

#### 場景：含敏感變數的輸出

- **當**文字輸出中包含 `NUGET_API_KEY=abc123xyz`
- **則**過濾後輸出為 `NUGET_API_KEY=[REDACTED]`

<!-- @trace
source: reverse-engineered
updated: 2026-04-08
code:
  - src/cmds/dotnet/binlog.rs
-->

---
### 規則：暫存檔案清理

RTK 為每次指令執行產生的暫存 binlog 檔案、暫存 TRX 結果目錄、以及暫存 format report JSON 檔案，應在過濾完成後自動刪除。暫存路徑使用時間戳 + PID + 序號組合以確保唯一性。若使用者自行指定路徑（`-bl:`、`--results-directory`、`--report`），則不清理該路徑。

#### 場景：自動 binlog 清理

- **當** RTK 注入暫存 binlog 路徑且指令完成
- **則**暫存 binlog 檔案被刪除

#### 場景：使用者自訂路徑保留

- **當**使用者傳入 `-bl:my.binlog`
- **則** RTK 不刪除 `my.binlog`

<!-- @trace
source: reverse-engineered
updated: 2026-04-08
code:
  - src/cmds/dotnet/dotnet_cmd.rs
-->

---
### 規則：失敗時原始輸出附加

當 `dotnet` 指令以非零結束碼退出時（build、test、restore），RTK 應在過濾摘要前附加原始 stdout 或 stderr 內容，確保使用者不會因過濾而遺失錯誤上下文。

#### 場景：建置失敗含 stderr

- **當** `dotnet build` 失敗且 stderr 包含錯誤訊息
- **則**輸出為 stderr 內容 + 空行 + 過濾後的摘要

<!-- @trace
source: reverse-engineered
updated: 2026-04-08
code:
  - src/cmds/dotnet/dotnet_cmd.rs
-->

---
### 規則：結束碼傳遞

當 `dotnet` 指令以非零結束碼退出時，RTK 應透過回傳值傳遞相同的結束碼，由上層呼叫者執行 `std::process::exit()`。

#### 場景：測試失敗結束碼

- **當** `dotnet test` 以結束碼 1 退出
- **則** RTK 回傳結束碼 1

<!-- @trace
source: reverse-engineered
updated: 2026-04-08
code:
  - src/cmds/dotnet/dotnet_cmd.rs
  - src/main.rs
-->

---
### 規則：ANSI 碼清除

所有文字解析路徑應先呼叫 `strip_ansi()` 移除 ANSI 轉義序列，確保正則解析不受終端色碼干擾。

#### 場景：含 ANSI 碼的輸出

- **當**文字輸出包含 `\x1b[31merror CS1002\x1b[0m`
- **則**解析器正確擷取 `error CS1002`

<!-- @trace
source: reverse-engineered
updated: 2026-04-08
code:
  - src/cmds/dotnet/binlog.rs
-->

---
### 規則：Token 追蹤

所有子指令（含 passthrough）應透過 `tracking::TimedExecution` 記錄原始輸出與過濾後輸出的大小，以便 `rtk gain` 報告 token 節省率。passthrough 模式記錄 0% 節省（raw 與 filtered 相同）。

#### 場景：build 指令追蹤

- **當** `rtk dotnet build` 完成
- **則**記錄原始指令名、RTK 指令名、原始輸出、與過濾後輸出至追蹤資料庫

<!-- @trace
source: reverse-engineered
updated: 2026-04-08
code:
  - src/cmds/dotnet/dotnet_cmd.rs
  - src/core/tracking.rs
-->

## 跨域依賴

| 方向 | 關聯規格 | 關聯欄位 |
|------|----------|----------|
| 依賴 | `src/core/utils.rs` | `strip_ansi()`、`truncate()`、`exit_code_from_output()`、`resolved_command()` |
| 依賴 | `src/core/tracking.rs` | `TimedExecution`、`track()` 記錄 token 節省 |
| 依賴 | `quick-xml` crate | TRX XML 解析、MSBuild 專案檔 MTP 偵測 |
| 依賴 | `flate2` crate | Binlog GZip 解壓縮 |
| 依賴 | `serde_json` crate | Format report JSON 解析、global.json 解析 |
| 依賴 | `chrono` crate | TRX 時間戳解析與持續時間計算 |
| 被依賴 | `src/main.rs` | `DotnetCommands` 路由至各 `run_*` 函式 |

## 關鍵程式碼路徑

- `src/main.rs` — `DotnetCommands` 列舉定義與路由（Build / Test / Restore / Format / Other）
- `src/cmds/dotnet/dotnet_cmd.rs` — 主指令調度器：`run_build()`、`run_test()`、`run_restore()`、`run_format()`、`run_passthrough()`，含引數注入、MTP 偵測、TRX 合併、格式化輸出
- `src/cmds/dotnet/binlog.rs` — MSBuild 二進位日誌解析器：`parse_build()`、`parse_test()`、`parse_restore()`、文字回退解析、敏感變數遮蔽、BinReader 二進位讀取器
- `src/cmds/dotnet/dotnet_trx.rs` — TRX 測試報告解析器：`parse_trx_file()`、`parse_trx_files_in_dir()`、多檔聚合與時間邊界計算
- `src/cmds/dotnet/dotnet_format_report.rs` — Format JSON 報告解析器：`parse_format_report()`
- `src/cmds/dotnet/mod.rs` — 模組入口（automod）
- `tests/fixtures/dotnet/` — 測試固件（format_success.json、format_changes.json、format_empty.json）
