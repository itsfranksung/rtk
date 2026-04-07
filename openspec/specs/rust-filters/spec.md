# Rust 生態系過濾器（rust-filters）

## 概述

RTK 的 Rust 生態系過濾器，負責攔截 `rtk cargo <subcommand>` 指令，將冗長的 Cargo 輸出壓縮為僅包含錯誤、警告與摘要的精簡格式。支援 build、check、test、clippy、install、nextest 六個子指令的專用過濾，以及非支援子指令的直接透傳。另提供通用的 `rtk err` 與 `rtk test` 包裝器，可對任意指令執行錯誤過濾或測試摘要擷取。

## 業務規則

### 規則：Cargo 指令路由

`rtk cargo <subcommand> [args]` 應根據子指令分派至對應的過濾函式。已實作的子指令為：build、test、clippy、check、install、nextest。未知子指令應透過 `external_subcommand` 機制直接透傳至 Cargo。

#### 場景：已知子指令

- **當**使用者執行 `rtk cargo build`、`rtk cargo test`、`rtk cargo clippy`、`rtk cargo check`、`rtk cargo install` 或 `rtk cargo nextest`
- **則** RTK 執行對應的 `cargo <subcommand>` 並將輸出傳入專用過濾器

#### 場景：未知子指令透傳

- **當**使用者執行 `rtk cargo fmt` 或任何未列出的子指令
- **則** RTK 透過 `run_passthrough` 直接執行 Cargo 並不過濾輸出

#### 場景：雙破折號（--）還原

- **當**使用者執行 `rtk cargo test -- --nocapture` 或 `rtk cargo clippy -- -D warnings`
- **則** RTK 從原始命令列偵測 `--` 分隔符，並在傳遞給 Cargo 時正確還原其位置（因 Clap 解析會移除 `--`）

---
### 規則：Cargo Build / Check 過濾

`filter_cargo_build` 同時用於 `cargo build` 與 `cargo check` 的輸出過濾。過濾器應移除所有 `Compiling`、`Checking`、`Downloading`、`Downloaded` 行，保留錯誤與警告區塊。

#### 場景：全部編譯成功

- **當**所有 crate 編譯成功且無錯誤或警告
- **則**過濾後輸出為 `cargo build (N crates compiled)` 格式，若有 `Finished` 行則附加該行

#### 場景：含編譯錯誤

- **當**輸出中出現 `error[EXXXX]:` 或 `error:` 開頭的行
- **則**過濾後輸出為 `cargo build: N errors, M warnings (K crates)` 摘要行，後接 `═══` 分隔線及至多 15 個錯誤/警告區塊
- 「aborting due to」與「could not compile」等摘要行應被跳過
- 「warning: `crate` generated N warnings」摘要行應被跳過

#### 場景：錯誤區塊截斷

- **當**錯誤/警告區塊超過 15 個
- **則**顯示前 15 個並附加 `... +N more issues`

---
### 規則：Cargo Test 過濾

`filter_cargo_test` 負責過濾 `cargo test` 輸出。應移除所有 `Compiling`、`Downloading`、`Downloaded`、`Finished` 行，以及 `running N tests` 行與個別 `test ... ok` 通過行。

#### 場景：全部測試通過（單套件）

- **當**所有測試通過且只有一個 test result 摘要行
- **則**過濾後輸出為 `cargo test: N passed (1 suite, X.XXs)` 的單行精簡格式

#### 場景：全部測試通過（多套件聚合）

- **當**多個測試套件（lib、main、integration、doc-tests）全部通過
- **則**過濾器聚合所有套件的結果，產出單行 `cargo test: N passed (M suites, X.XXs)` 格式
- ignored 與 filtered out 計數若大於零則一併顯示，如 `cargo test: 63 passed, 5 ignored, 2 filtered out (2 suites, 0.70s)`

#### 場景：含測試失敗

- **當**輸出中包含 `failures:` 段落
- **則**過濾後輸出以 `FAILURES (N):` 開頭，後接 `═══` 分隔線及至多 10 筆編號的失敗項目（每項截斷至 200 字元），再附加各個 `test result:` 摘要行
- 不進行套件聚合

#### 場景：失敗截斷

- **當**失敗項目超過 10 個
- **則**顯示前 10 個並附加 `... +N more failures`

#### 場景：編譯錯誤回退

- **當** `cargo test` 輸出無測試結果但包含編譯錯誤
- **則**回退至 `filter_cargo_build` 並將前綴 `cargo build:` 替換為 `cargo test:`

#### 場景：聚合正規式失敗回退

- **當** test result 行格式不符合預期的正規式
- **則**直接顯示原始 test result 行（不嘗試聚合）

---
### 規則：Cargo Clippy 過濾

`filter_cargo_clippy` 負責過濾 `cargo clippy` 輸出。應移除所有 `Compiling`、`Checking`、`Downloading`、`Downloaded`、`Finished` 行，並按 lint 規則名稱將警告分組。

#### 場景：無問題

- **當** Clippy 未報告任何錯誤或警告
- **則**過濾後輸出為 `cargo clippy: No issues found`

#### 場景：含警告與錯誤

- **當** Clippy 輸出包含警告與錯誤
- **則**過濾後輸出為 `cargo clippy: N errors, M warnings` 摘要行，後接 `═══` 分隔線
- 錯誤詳情至多顯示 5 筆（超出附加 `... +N more errors`）
- 警告按規則名稱（從方括號 `[rule_name]` 擷取）分組，按出現次數降序排列
- 每條規則顯示名稱與出現次數（如 `unused_variables (3x)`），附至多 3 個位置
- 規則超過 15 條時附加 `... +N more rules`

#### 場景：雜訊行過濾

- 「warning: `crate` generated N warnings」摘要行應被跳過
- 「error: aborting due to」與「error: could not compile」應被跳過

---
### 規則：Cargo Install 過濾

`filter_cargo_install` 負責過濾 `cargo install` 輸出。應移除所有 `Compiling`、`Downloading`、`Downloaded`、`Locking`、`Updating`、`Adding`、`Finished`、`Blocking waiting for file lock` 行。

#### 場景：安裝成功

- **當**安裝成功完成
- **則**過濾後輸出為 `cargo install (crate_name version, N deps compiled)` 格式
- 若有 `Replacing` / `Replaced` 行或可操作的 warning 行，則附加顯示

#### 場景：已安裝（最新版）

- **當**輸出包含 `Ignored package`（代表已是最新版）
- **則**過濾後輸出為 `cargo install: <crate_name> already installed`

#### 場景：安裝錯誤

- **當**安裝過程出現編譯錯誤
- **則**過濾後輸出為 `cargo install: N error(s) (crate_name version, M deps compiled)` 摘要，後接 `═══` 分隔線及至多 15 個錯誤區塊

---
### 規則：Cargo Nextest 過濾

`filter_cargo_nextest` 負責過濾 `cargo nextest` 輸出。應移除所有 `Compiling`、`Downloading`、`Downloaded`、`Finished`、`Locking`、`Updating` 行，以及分隔線（`────`）、`PASS` 行、`Nextest run ID` 行。

#### 場景：全部通過

- **當**所有 nextest 測試通過
- **則**過濾後輸出為 `cargo nextest: N passed (M binaries, X.Xs)` 單行格式
- skipped 若大於零則一併顯示

#### 場景：含失敗

- **當** nextest 輸出包含 `FAIL` 行
- **則**過濾後輸出依序列出各失敗區塊（header + body），後接 `cargo nextest: N passed, M failed (X.Xs)` 摘要行
- 若有取消行（`Cancelling` / `Canceling`）則附加 `Cancelling due to test failure`

#### 場景：Summary 後方雜訊過濾

- **當** nextest 輸出中 `Summary` 行之後有重複的 FAIL 行或 `error: test run failed`
- **則**過濾器跳過 Summary 之後的所有行

---
### 規則：通用錯誤過濾器（rtk err）

`rtk err <command>` 應執行任意指令，合併 stdout 與 stderr，並僅保留匹配錯誤/警告模式的行及其上下文。

#### 場景：指令成功無錯誤

- **當**指令成功完成且無任何錯誤行
- **則**過濾後輸出為 `[ok] Command completed successfully (no errors)`

#### 場景：指令失敗無匹配錯誤

- **當**指令以非零結束碼退出但無匹配的錯誤行
- **則**過濾後輸出為 `[FAIL] Command failed (exit code: N)` 並附加輸出的最後 10 行

#### 場景：偵測到錯誤行

- **當**輸出中包含匹配錯誤模式的行
- **則**過濾後輸出僅包含錯誤行及其上下文（縮排延續行），以連續兩個空行作為區塊結束

#### 場景：錯誤模式清單

過濾器應匹配以下模式（不分大小寫除 Rust 專用模式外）：
- 通用：含 `error`、`err`、`warning`、`warn`、`failed`、`failure`、`exception`、`panic` 的行
- Rust：`error[EXXXX]:` 格式與 `--> file:line:col` 位置行
- Python：`Traceback` 與 `File "...", line N`
- JavaScript/TypeScript：`at ...:line:col` 堆疊行
- Go：`file.go:line:` 格式

---
### 規則：通用測試包裝器（rtk test）

`rtk test <command>` 應執行任意測試指令，合併 stdout 與 stderr，並根據偵測到的測試框架擷取摘要。

#### 場景：Cargo Test 偵測

- **當**指令包含 `cargo test`
- **則**擷取 `test result:` 行與 `FAILED` 行

#### 場景：Pytest 偵測

- **當**指令包含 `pytest`
- **則**擷取含 `passed` / `failed` / `error` 的行與 `FAILED` 行

#### 場景：Jest 偵測

- **當**指令包含 `jest`、`npm test` 或 `yarn test`
- **則**擷取 `Tests:` / `Test Suites:` 行與 `FAIL` / 含 `✕` 的行

#### 場景：Go Test 偵測

- **當**指令包含 `go test`
- **則**擷取 `ok` / `FAIL` / `---` 開頭的行

#### 場景：失敗截斷

- **當**失敗項目超過 10 個
- **則**顯示前 10 個並附加 `... +N more failures`

#### 場景：無摘要回退

- **當**未能偵測到任何測試框架摘要行
- **則**顯示輸出的最後 5 行（去除空行）

---
### 規則：結束碼傳遞

所有 Cargo 過濾器與通用包裝器（err/test）應透過 `std::process::exit()` 傳遞底層指令的結束碼。

#### 場景：Cargo 指令失敗

- **當** `cargo build` 以非零結束碼退出
- **則** RTK 以相同結束碼退出

#### 場景：通用包裝器指令失敗

- **當** `rtk err <command>` 中的指令以非零結束碼退出
- **則** RTK 以相同結束碼退出

---
### 規則：Token 追蹤

所有過濾器應透過 `tracking::TimedExecution` 記錄原始輸出與過濾後輸出至 SQLite 資料庫，以計算 token 節省率。

#### 場景：Cargo 指令追蹤

- **當** `rtk cargo build` 完成後
- **則** `timer.track()` 被呼叫，記錄原始指令字串、RTK 格式字串、原始輸出與過濾後輸出

#### 場景：通用包裝器追蹤

- **當** `rtk err <command>` 完成後
- **則** `timer.track()` 被呼叫，記錄 `<command>` 為工具名稱、`rtk run-err` 為 RTK 名稱

---
### 規則：Tee 回退機制

Cargo 過濾器使用 `RunOptions::with_tee()` 選項，通用包裝器使用 `tee_and_hint()`。當過濾後輸出可能不完整時，tee 機制應保存原始輸出並附加提示訊息，讓使用者可取回完整輸出。

#### 場景：Tee 提示附加

- **當**底層指令以非零結束碼退出且 tee 機制產生提示
- **則**過濾後輸出末尾附加 tee 提示行

---
### 規則：跨平台指令執行

通用包裝器（err/test）應根據目標平台選擇 shell：在 Windows 上使用 `cmd /C`，在 Unix 上使用 `sh -c`。Cargo 過濾器則透過 `resolved_command("cargo")` 取得正確的 Cargo 路徑。

#### 場景：Windows 執行

- **當**在 Windows 上執行 `rtk err <command>`
- **則**透過 `cmd /C <command>` 執行

#### 場景：Unix 執行

- **當**在 Unix 上執行 `rtk err <command>`
- **則**透過 `sh -c <command>` 執行

---
### 規則：Verbose 模式

所有過濾器與包裝器支援 verbose 旗標。當 verbose > 0 時，應在 stderr 印出正在執行的指令。

#### 場景：Verbose 輸出

- **當**使用者以 `rtk -v cargo build` 執行
- **則** stderr 印出 `Running: cargo build [args]`

## 跨域依賴

| 方向 | 關聯規格 | 關聯欄位 |
|------|----------|----------|
| 依賴 | `src/core/runner.rs` | `run_filtered()` 共用執行器 |
| 依賴 | `src/core/runner.rs` | `run_passthrough()` 透傳執行器 |
| 依賴 | `src/core/tracking.rs` | `TimedExecution`、`track()` token 追蹤 |
| 依賴 | `src/core/tee.rs` | `tee_and_hint()` 原始輸出回退 |
| 依賴 | `src/core/utils.rs` | `resolved_command()`、`truncate()`、`exit_code_from_output()` |
| 被依賴 | `src/main.rs` | `Commands::Cargo`、`Commands::Err`、`Commands::Test` 路由 |

## 關鍵程式碼路徑

- `src/main.rs` — 指令路由，將 `cargo <subcommand>` 導向 `cargo_cmd::run()`，`err` / `test` 導向 `runner`
- `src/cmds/rust/cargo_cmd.rs` — Cargo 專用過濾器實作（build、check、test、clippy、install、nextest）
- `src/cmds/rust/runner.rs` — 通用 err/test 包裝器實作
- `src/cmds/rust/mod.rs` — Rust 生態系模組入口（automod）
- `src/core/runner.rs` — 共用的 `run_filtered()` 與 `run_passthrough()` 基礎設施
