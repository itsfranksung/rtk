# Maven 測試過濾器（Maven Test Filter）

## 概述

RTK 的 Maven Surefire 測試輸出過濾器，負責攔截 `rtk mvn test` 指令，將冗長的 Maven 測試輸出壓縮為僅包含摘要與失敗資訊的精簡格式，達到 80% 以上的 token 節省。支援多模組聚合、跳過測試計數、以及非測試子指令的 TOML 透傳。

## 業務規則

### 規則：Maven 測試指令路由

`rtk mvn test [args]` 應執行 `mvn test [args]`，擷取 stdout 與 stderr，並將合併輸出傳入 Surefire 過濾器後顯示結果。非測試子指令（`rtk mvn compile`、`rtk mvn package` 等）應透傳至現有的 TOML 過濾器。

#### 場景：直接呼叫 mvn test

- **當**使用者執行 `rtk mvn test`
- **則** RTK 執行 `mvn test`，將輸出傳入 Surefire 解析器，並顯示過濾後的結果

#### 場景：帶參數的 mvn test

- **當**使用者執行 `rtk mvn test -pl submodule -Dtest=FooTest`
- **則** RTK 將所有參數原樣傳遞給 `mvn test` 並過濾輸出

#### 場景：非測試子指令透傳

- **當**使用者執行 `rtk mvn compile`
- **則** RTK 路由至現有的 `mvn-build.toml` TOML 過濾器（而非 Surefire 解析器）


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
### 規則：Surefire 全數通過摘要

當所有測試通過時，過濾器應產生單行摘要，格式為 `mvn test: N passed`，其中 N 為從 Surefire `Tests run:` 摘要行擷取的測試總數。

#### 場景：單模組全部通過

- **當** Maven Surefire 輸出包含 `Tests run: 25, Failures: 0, Errors: 0, Skipped: 0`
- **則**過濾後輸出為 `mvn test: 25 passed`

#### 場景：全部通過但有跳過的測試

- **當** Surefire 輸出包含 `Tests run: 25, Failures: 0, Errors: 0, Skipped: 3`
- **則**過濾後輸出為 `mvn test: 22 passed, 3 skipped`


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
### 規則：Surefire 失敗擷取

當測試失敗時，過濾器應顯示摘要行，後接編號的失敗清單。每筆失敗項目應包含：`[FAIL]` 前綴、完整類別路徑的測試方法名稱、例外訊息的第一行、以及堆疊追蹤中的來源位置（file:line）。每筆失敗的堆疊追蹤深度應限制為最多 5 層。

#### 場景：單一測試失敗

- **當** Surefire 輸出包含一個帶有 `<<< FAILURE!` 的測試及其堆疊追蹤
- **則**過濾後輸出包含摘要行及一筆編號失敗項目，含測試名稱、例外訊息及來源位置

#### 場景：測試錯誤（非斷言失敗）

- **當** Surefire 輸出包含帶有 `<<< ERROR!` 的測試（例如 NullPointerException）
- **則**過濾器以與 `<<< FAILURE!` 相同方式處理，並納入失敗清單

#### 場景：跨類別的多筆失敗

- **當** Surefire 輸出包含 2 個測試類別中的 3 筆失敗
- **則**過濾後輸出依序列出全部 3 筆失敗，各自包含對應的類別名稱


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
### 規則：Surefire 多模組聚合

對於 Maven 多模組專案，過濾器應累計所有模組的測試數量（每個模組各自產生 `T E S T S` 區段），並產出單一聚合摘要。

#### 場景：多模組全部通過

- **當** Maven 輸出包含 2 個模組，各有 `Tests run: 10, Failures: 0, Errors: 0, Skipped: 0`
- **則**過濾後輸出為 `mvn test: 20 passed`

#### 場景：多模組其中一個含失敗

- **當**模組 A 有 10 個通過，模組 B 有 8 個通過 + 2 個失敗
- **則**過濾後輸出顯示 `mvn test: 18 passed, 2 failed`，後接模組 B 的失敗清單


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
### 規則：Surefire 雜訊過濾

過濾器應移除所有符合以下模式的行：`[INFO] ---` 分隔行、`[INFO] Building...`、`[INFO] Downloading...`、`[INFO] Downloaded...`、Maven 生命週期外掛行（`[INFO] --- maven-surefire-plugin:...`）、以及空白 `[INFO]` 行。

#### 場景：建置雜訊已移除

- **當** Surefire 輸出中混雜著 50 行 `[INFO] Downloading...` 及 `[INFO] ---` 分隔行與測試結果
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
### 規則：Surefire Token 節省率

過濾器應在典型 Maven 測試輸出上達到至少 80% 的 token 節省率（計算方式為 `1 - output_tokens / input_tokens`，以空白字元分詞計數）。

#### 場景：全部通過時的 token 節省

- **當** `mvn test` 產生 3000+ token 的輸出且全部測試通過
- **則**過濾後輸出少於 600 token（80%+ 節省）

#### 場景：含失敗時的 token 節省

- **當** `mvn test` 產生 5000+ token 的輸出且含 2 個測試失敗
- **則**過濾後輸出少於 1000 token（80%+ 節省）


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
### 規則：Maven 結束碼傳遞

當 `mvn test` 以非零結束碼退出時，RTK 應透過 `std::process::exit()` 傳遞相同的結束碼。

#### 場景：測試失敗結束碼

- **當** `mvn test` 以結束碼 1 退出（測試失敗）
- **則** RTK 以結束碼 1 退出

#### 場景：建置錯誤結束碼

- **當** `mvn test` 以結束碼 1 退出（測試前的編譯錯誤）
- **則** RTK 以結束碼 1 退出並顯示錯誤輸出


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
### 規則：Maven Hook 改寫規則

`discover/rules.rs` 應包含一條 `RtkRule`，匹配 `^mvn\s+test\b` 並改寫為 `rtk mvn test`，類別為 "Test"，savings_pct 為 90.0。

#### 場景：Hook 改寫 mvn test

- **當** Claude Code hook 攔截到 `mvn test -pl core`
- **則**指令被改寫為 `rtk mvn test -pl core`

#### 場景：Hook 不改寫 mvn compile

- **當** Claude Code hook 攔截到 `mvn compile`
- **則**由現有的 `mvn compile` 規則處理（而非測試規則）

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
| 依賴 | `mvn-build.toml` | 非測試子指令的 TOML 透傳過濾器 |
| 被依賴 | `src/core/tracking.rs` | `track_command()` 記錄 token 節省 |

## 關鍵程式碼路徑

- `src/main.rs` — 指令路由，將 `mvn test` 導向 Java 測試模組
- `src/cmds/java/mvn_test.rs` — Maven Surefire 測試過濾器實作
- `src/cmds/java/mod.rs` — Java 生態系模組入口
- `src/discover/rules.rs` — Hook 改寫規則定義
- `tests/fixtures/java/mvn_test_*.txt` — 測試固件
