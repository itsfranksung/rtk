## Why

RTK 目前支援 Python（pytest）、Rust（cargo test）、JavaScript（vitest/playwright）、Go（go test）、Ruby（rspec/rake）的專屬測試過濾器，但 Java 生態系完全缺席。`mvn test` 和 `gradle test` 的原始輸出充滿建置噪音（dependency download、lifecycle log、分隔線），LLM 需要消耗大量 token 才能從中找到失敗資訊。加入專屬過濾器預估可達 90%+ token 節省。

## What Changes

1. 新增 `src/cmds/java/` 模組，包含 Maven Surefire 和 Gradle Test 的 state machine 解析器
2. `rtk mvn test` — 專屬 Maven 測試過濾：僅顯示失敗測試 + 摘要行，過濾掉 `[INFO]` 噪音、dependency download、lifecycle log
3. `rtk gradle test` — 專屬 Gradle 測試過濾：僅顯示失敗測試 + 摘要行，過濾掉 UP-TO-DATE task、dependency resolve、Daemon 訊息
4. `mvn`/`gradle` 的非 test 子命令透過 TOML passthrough 處理（沿用現有 `mvn-build.toml` 和 `gradle.toml`）
5. `discover/rules.rs` 加入 `mvn test` 和 `gradle test` 的 hook 改寫規則
6. Windows 上偵測 `gradlew.bat` 以確保跨平台支援

## Non-Goals

- 不修改 `runner.rs::extract_test_summary()` — 既有程式碼不動
- 不修改 `init.rs` — hook 改寫由 `discover/rules.rs` 的 `RtkRule` 處理，`init.rs` 僅負責安裝 hook 腳本
- 不將 `mvn verify` 加入 `mvn-build.toml` — `mvn verify` 包含測試階段，不該被建置過濾器吞掉測試結果
- 不支援 TestNG — 第一版僅支援 JUnit/Surefire 和 Gradle Test，TestNG 格式差異大，留待未來擴展
- 不支援 Maven Failsafe（整合測試 plugin）— 範圍限於 Surefire 單元測試

## Capabilities

### New Capabilities

- `mvn-test-filter`: Maven Surefire 測試輸出過濾 — state machine 解析，僅保留失敗測試詳情與摘要
- `gradle-test-filter`: Gradle Test 測試輸出過濾 — state machine 解析，僅保留失敗測試詳情與摘要

### Modified Capabilities

（無）

## Impact

- Affected specs: `mvn-test-filter`（新增）、`gradle-test-filter`（新增）
- Affected code:
  - `src/cmds/java/mod.rs`（新增）
  - `src/cmds/java/mvn_test.rs`（新增）
  - `src/cmds/java/gradle_test.rs`（新增）
  - `src/cmds/mod.rs`（修改 — 加入 `pub mod java`）
  - `src/main.rs`（修改 — 註冊 Commands::Mvn、Commands::Gradle）
  - `src/discover/rules.rs`（修改 — 加入改寫規則）
  - `CLAUDE.md`（修改 — 命令列表加入 Java test）
