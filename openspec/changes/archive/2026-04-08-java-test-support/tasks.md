## 1. 模組結構與 CLI 路由

- [x] 1.1 建立 `src/cmds/java/mod.rs`，在 `src/cmds/mod.rs` 加入 `pub mod java`，確保 Maven test command routing 和 Gradle test command routing 的模組入口
- [x] 1.2 在 `src/main.rs` 註冊 `Commands::Mvn`（含 `MvnCommands::Test` + `Other` external subcommand passthrough）和 `Commands::Gradle`（含 `GradleCommands::Test` + `Other` external subcommand passthrough），match 分支分別呼叫 `mvn_test::run()` 和 `gradle_test::run()`

## 2. 過濾器實作

- [x] 2.1 [P] 實作 `src/cmds/java/mvn_test.rs`：`run()` 執行 `mvn test [args]` 並呼叫 `filter_surefire_output()` state machine 解析。涵蓋 Surefire noise filtering（移除 `[INFO] ---`、`Downloading`、`Downloaded`、lifecycle plugin 行、空白 `[INFO]`）、Surefire all-pass summary（格式 `mvn test: N passed`，有 skipped 時顯示 `N passed, M skipped`）、Surefire failure extraction（`[FAIL]` 前綴 + 完整類別方法名 + 例外訊息首行 + 來源位置，stack trace 限 5 行）、Surefire multi-module aggregation（累加多個 `T E S T S` 段落的計數為單一摘要）、Maven exit code propagation（非零 exit code 透過 `std::process::exit()` 傳播）
- [x] 2.2 [P] 實作 `src/cmds/java/gradle_test.rs`：`run()` 執行 gradle test 並呼叫 `filter_gradle_test_output()` state machine 解析。涵蓋 Gradle test command routing（Unix 用 `gradle`、偵測 `./gradlew`；Windows 偵測 `gradlew.bat`，均 fallback 到 PATH 上的 `gradle`）、Gradle noise filtering（移除 `Configuring project`、`Resolving dependencies`、`Download(ing)`、`Starting a Gradle Daemon`、`UP-TO-DATE`/`NO-SOURCE`/`FROM-CACHE` task、`* What went wrong:`/`* Try:` 段落）、Gradle all-pass summary（格式 `gradle test: N passed`）、Gradle failure extraction（`[FAIL] ClassName > methodName` + 例外訊息 + 來源位置）、Gradle multi-project aggregation（累加多個 `:subproject:test` 的計數）、Gradle exit code propagation

## 3. 測試與 Fixtures

- [x] 3.1 [P] 建立 Maven 測試 fixtures（全部通過、單一失敗、多類別失敗、多模組、無測試）並撰寫 `mvn_test.rs` 的 `#[cfg(test)] mod tests`：snapshot tests（`assert_snapshot!`）+ Surefire token savings 驗證（斷言 >= 80% 節省率）
- [x] 3.2 [P] 建立 Gradle 測試 fixtures（全部通過、單一失敗、多失敗、多 subproject、無測試）並撰寫 `gradle_test.rs` 的 `#[cfg(test)] mod tests`：snapshot tests（`assert_snapshot!`）+ Gradle token savings 驗證（斷言 >= 80% 節省率）

## 4. Hook 規則與文件更新

- [x] 4.1 [P] 在 `src/discover/rules.rs` 加入 Maven hook rewrite rule（pattern `^mvn\s+test\b` → `rtk mvn test`，category "Test"，savings_pct 90.0）和 Gradle hook rewrite rule（pattern `^(\.?/?)gradlew?\s+test\b` → `rtk gradle test`，rewrite_prefixes 含 `gradle`/`gradlew`/`./gradlew`）
- [x] 4.2 [P] 更新 `CLAUDE.md` 命令列表，在 Test 區段加入 `rtk mvn test` (90%) 和 `rtk gradle test` (90%)
