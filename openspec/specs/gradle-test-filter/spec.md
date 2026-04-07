# Gradle 測試過濾器（Gradle Test Filter）

## 概述

RTK 的 Gradle 測試輸出過濾器，負責攔截 `rtk gradle test` 指令，將冗長的 Gradle 測試輸出壓縮為僅包含摘要與失敗資訊的精簡格式，達到 80% 以上的 token 節省。支援 Gradle Wrapper 自動偵測、多專案聚合、以及非測試子指令的 TOML 透傳。

## 業務規則

### 規則：Gradle 測試指令路由

`rtk gradle test [args]` 應執行 Gradle 測試指令，擷取 stdout 與 stderr，並將合併輸出傳入 Gradle 測試過濾器後顯示結果。在 Unix 上，RTK 應從 PATH 使用 `gradle`。在 Windows 上，RTK 應偵測並優先使用專案目錄中的 `gradlew.bat`，找不到時回退至 PATH 中的 `gradle`。非測試子指令（`rtk gradle build` 等）應透傳至現有的 `gradle.toml` TOML 過濾器。

#### 場景：直接呼叫 gradle test

- **當**使用者執行 `rtk gradle test`
- **則** RTK 執行 `gradle test`，將輸出傳入 Gradle 測試解析器，並顯示過濾後的結果

#### 場景：Gradle Wrapper 呼叫

- **當**使用者執行 `rtk gradle test` 且當前目錄存在 `./gradlew`（Unix）或 `gradlew.bat`（Windows）
- **則** RTK 使用 Wrapper 腳本而非系統的 `gradle` 執行檔

#### 場景：帶參數的 Gradle 測試

- **當**使用者執行 `rtk gradle test --tests "com.example.FooTest"`
- **則** RTK 將所有參數原樣傳遞給 `gradle test` 並過濾輸出

#### 場景：非測試子指令透傳

- **當**使用者執行 `rtk gradle build`
- **則** RTK 路由至現有的 `gradle.toml` TOML 過濾器（而非測試解析器）


<!-- @trace
source: java-test-support
updated: 2026-04-08
code:
  - src/core/tracking.rs
  - src/cmds/java/mod.rs
  - tests/fixtures/java/mvn_test_multi_module.txt
  - src/main.rs
  - tests/fixtures/java/mvn_test_all_pass.txt
  - src/discover/rules.rs
  - src/cmds/mod.rs
  - tests/fixtures/java/gradle_test_all_pass.txt
  - tests/fixtures/java/gradle_test_failures.txt
  - tests/fixtures/java/mvn_test_failures.txt
tests:
  - src/cmds/java/mvn_test.rs
  - src/cmds/java/gradle_test.rs
-->

---
### 規則：全數通過摘要

當所有測試通過時，過濾器應產生單行摘要，格式為 `gradle test: N passed`，其中 N 從 `N tests completed, 0 failed` 摘要行中擷取。

#### 場景：全部測試通過

- **當** Gradle 測試輸出包含 `25 tests completed, 0 failed`
- **則**過濾後輸出為 `gradle test: 25 passed`


<!-- @trace
source: java-test-support
updated: 2026-04-08
code:
  - src/core/tracking.rs
  - src/cmds/java/mod.rs
  - tests/fixtures/java/mvn_test_multi_module.txt
  - src/main.rs
  - tests/fixtures/java/mvn_test_all_pass.txt
  - src/discover/rules.rs
  - src/cmds/mod.rs
  - tests/fixtures/java/gradle_test_all_pass.txt
  - tests/fixtures/java/gradle_test_failures.txt
  - tests/fixtures/java/mvn_test_failures.txt
tests:
  - src/cmds/java/mvn_test.rs
  - src/cmds/java/gradle_test.rs
-->

---
### 規則：失敗擷取

當測試失敗時，過濾器應顯示摘要行，後接編號的失敗清單。每筆失敗項目應包含：`[FAIL]` 前綴、測試類別與方法名稱（格式：`ClassName > methodName`）、例外訊息的第一行、以及堆疊追蹤中的來源位置（file:line）。

#### 場景：單一測試失敗

- **當** Gradle 輸出包含 `AppTest > testSomething FAILED` 及其堆疊追蹤
- **則**過濾後輸出包含一筆編號失敗項目，含 `[FAIL] AppTest > testSomething`、例外訊息及來源位置

#### 場景：多筆失敗

- **當** Gradle 輸出包含 3 個不同類別的測試失敗
- **則**過濾後輸出依序列出全部 3 筆失敗


<!-- @trace
source: java-test-support
updated: 2026-04-08
code:
  - src/core/tracking.rs
  - src/cmds/java/mod.rs
  - tests/fixtures/java/mvn_test_multi_module.txt
  - src/main.rs
  - tests/fixtures/java/mvn_test_all_pass.txt
  - src/discover/rules.rs
  - src/cmds/mod.rs
  - tests/fixtures/java/gradle_test_all_pass.txt
  - tests/fixtures/java/gradle_test_failures.txt
  - tests/fixtures/java/mvn_test_failures.txt
tests:
  - src/cmds/java/mvn_test.rs
  - src/cmds/java/gradle_test.rs
-->

---
### 規則：多專案聚合

對於 Gradle 多專案建置，過濾器應累計所有子專案的測試數量（每個子專案各自產生 `> Task :subproject:test` 區段），並產出單一聚合摘要。

#### 場景：多專案全部通過

- **當** Gradle 輸出包含 `:core:test`（10 個測試）與 `:app:test`（15 個測試），全部通過
- **則**過濾後輸出為 `gradle test: 25 passed`

#### 場景：多專案含失敗

- **當** `:core:test` 有 10 個通過，`:app:test` 有 8 個通過 + 2 個失敗
- **則**過濾後輸出顯示 `gradle test: 18 passed, 2 failed`，後接 `:app:test` 的失敗清單


<!-- @trace
source: java-test-support
updated: 2026-04-08
code:
  - src/core/tracking.rs
  - src/cmds/java/mod.rs
  - tests/fixtures/java/mvn_test_multi_module.txt
  - src/main.rs
  - tests/fixtures/java/mvn_test_all_pass.txt
  - src/discover/rules.rs
  - src/cmds/mod.rs
  - tests/fixtures/java/gradle_test_all_pass.txt
  - tests/fixtures/java/gradle_test_failures.txt
  - tests/fixtures/java/mvn_test_failures.txt
tests:
  - src/cmds/java/mvn_test.rs
  - src/cmds/java/gradle_test.rs
-->

---
### 規則：雜訊過濾

過濾器應移除所有符合以下模式的行：`> Configuring project`、`> Resolving dependencies`、`Download(ing) http...`、`Starting a Gradle Daemon`、`> Task :xxx UP-TO-DATE` / `NO-SOURCE` / `FROM-CACHE`、`FAILURE: Build failed with an exception.`、以及 `* What went wrong:` / `* Try:` 建議段落。

#### 場景：建置雜訊已移除

- **當** Gradle 測試輸出中混雜著相依性解析及 Daemon 啟動行與測試結果
- **則**過濾後輸出中不出現任何雜訊行


<!-- @trace
source: java-test-support
updated: 2026-04-08
code:
  - src/core/tracking.rs
  - src/cmds/java/mod.rs
  - tests/fixtures/java/mvn_test_multi_module.txt
  - src/main.rs
  - tests/fixtures/java/mvn_test_all_pass.txt
  - src/discover/rules.rs
  - src/cmds/mod.rs
  - tests/fixtures/java/gradle_test_all_pass.txt
  - tests/fixtures/java/gradle_test_failures.txt
  - tests/fixtures/java/mvn_test_failures.txt
tests:
  - src/cmds/java/mvn_test.rs
  - src/cmds/java/gradle_test.rs
-->

---
### 規則：Token 節省率

過濾器應在典型 Gradle 測試輸出上達到至少 80% 的 token 節省率（計算方式為 `1 - output_tokens / input_tokens`，以空白字元分詞計數）。

#### 場景：全部通過時的 token 節省

- **當** `gradle test` 產生 2000+ token 的輸出且全部測試通過
- **則**過濾後輸出少於 400 token（80%+ 節省）

#### 場景：含失敗時的 token 節省

- **當** `gradle test` 產生 4000+ token 的輸出且含 3 個測試失敗
- **則**過濾後輸出少於 800 token（80%+ 節省）


<!-- @trace
source: java-test-support
updated: 2026-04-08
code:
  - src/core/tracking.rs
  - src/cmds/java/mod.rs
  - tests/fixtures/java/mvn_test_multi_module.txt
  - src/main.rs
  - tests/fixtures/java/mvn_test_all_pass.txt
  - src/discover/rules.rs
  - src/cmds/mod.rs
  - tests/fixtures/java/gradle_test_all_pass.txt
  - tests/fixtures/java/gradle_test_failures.txt
  - tests/fixtures/java/mvn_test_failures.txt
tests:
  - src/cmds/java/mvn_test.rs
  - src/cmds/java/gradle_test.rs
-->

---
### 規則：結束碼傳遞

當 `gradle test` 以非零結束碼退出時，RTK 應透過 `std::process::exit()` 傳遞相同的結束碼。

#### 場景：測試失敗結束碼

- **當** `gradle test` 以結束碼 1 退出（測試失敗）
- **則** RTK 以結束碼 1 退出


<!-- @trace
source: java-test-support
updated: 2026-04-08
code:
  - src/core/tracking.rs
  - src/cmds/java/mod.rs
  - tests/fixtures/java/mvn_test_multi_module.txt
  - src/main.rs
  - tests/fixtures/java/mvn_test_all_pass.txt
  - src/discover/rules.rs
  - src/cmds/mod.rs
  - tests/fixtures/java/gradle_test_all_pass.txt
  - tests/fixtures/java/gradle_test_failures.txt
  - tests/fixtures/java/mvn_test_failures.txt
tests:
  - src/cmds/java/mvn_test.rs
  - src/cmds/java/gradle_test.rs
-->

---
### 規則：Hook 改寫規則

`discover/rules.rs` 應包含一條 `RtkRule`，匹配 `^(\.?/?)gradlew?\s+test\b` 並改寫為 `rtk gradle test`，類別為 "Test"，savings_pct 為 90.0。此規則應匹配 `gradle test`、`gradlew test` 及 `./gradlew test`。

#### 場景：Hook 改寫 gradle test

- **當** Claude Code hook 攔截到 `gradle test`
- **則**指令被改寫為 `rtk gradle test`

#### 場景：Hook 改寫 gradlew test

- **當** Claude Code hook 攔截到 `./gradlew test --tests "FooTest"`
- **則**指令被改寫為 `rtk gradle test --tests "FooTest"`

<!-- @trace
source: java-test-support
updated: 2026-04-08
code:
  - src/core/tracking.rs
  - src/cmds/java/mod.rs
  - tests/fixtures/java/mvn_test_multi_module.txt
  - src/main.rs
  - tests/fixtures/java/mvn_test_all_pass.txt
  - src/discover/rules.rs
  - src/cmds/mod.rs
  - tests/fixtures/java/gradle_test_all_pass.txt
  - tests/fixtures/java/gradle_test_failures.txt
  - tests/fixtures/java/mvn_test_failures.txt
tests:
  - src/cmds/java/mvn_test.rs
  - src/cmds/java/gradle_test.rs
-->

## 跨域依賴

| 方向 | 關聯規格 | 關聯欄位 |
|------|----------|----------|
| 依賴 | `discover/rules.rs` | `RtkRule` 的 `pattern` 與 `rewrite` 欄位 |
| 依賴 | `gradle.toml` | 非測試子指令的 TOML 透傳過濾器 |
| 被依賴 | `src/core/tracking.rs` | `track_command()` 記錄 token 節省 |

## 關鍵程式碼路徑

- `src/main.rs` — 指令路由，將 `gradle test` 導向 Java 測試模組
- `src/cmds/java/gradle_test.rs` — Gradle 測試過濾器實作
- `src/cmds/java/mod.rs` — Java 生態系模組入口
- `src/discover/rules.rs` — Hook 改寫規則定義
- `tests/fixtures/java/gradle_test_*.txt` — 測試固件
