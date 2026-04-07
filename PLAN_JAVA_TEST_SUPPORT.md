# 執行計畫：RTK 加入 Java Unit Test 支援

## 目標

讓 `rtk mvn test`、`rtk gradle test` 擁有與 `rtk pytest`、`rtk cargo test` 同等的專屬測試過濾能力（僅顯示失敗 + 摘要，~90% token 節省）。

---

## 現況分析

### 已有的 Java 相關程式碼

| 檔案 | 功能 | 缺口 |
|------|------|------|
| `src/filters/mvn-build.toml` | Maven 建置過濾（compile/package/clean/install） | `match_command` 不含 `test` |
| `src/filters/gradle.toml` | Gradle 建置過濾（砍 UP-TO-DATE 等噪音） | 無測試結果解析 |
| `src/filters/spring-boot.toml` | Spring Boot 啟動日誌過濾 | 與測試無關 |
| `src/discover/rules.rs:489` | `mvn compile/package/clean/install` → `rtk mvn` | 不含 `mvn test` |

### 需要解析的輸出格式

**Maven Surefire（`mvn test`）：**
```
[INFO] -------------------------------------------------------
[INFO]  T E S T S
[INFO] -------------------------------------------------------
[INFO] Running com.example.AppTest
[INFO] Tests run: 5, Failures: 1, Errors: 0, Skipped: 0, Time elapsed: 0.123 s <<< FAILURE!
[INFO] com.example.AppTest.testSomething -- Time elapsed: 0.012 s <<< FAILURE!
org.opentest4j.AssertionFailedError: expected: <true> but was: <false>
    at org.junit.jupiter.api.AssertionUtils.fail(...)
    at com.example.AppTest.testSomething(AppTest.java:15)
[INFO]
[INFO] Results:
[INFO]
[INFO] Tests run: 5, Failures: 1, Errors: 0, Skipped: 0
[INFO]
[INFO] BUILD FAILURE
```

**Gradle Test（`gradle test`）：**
```
> Task :test

com.example.AppTest > testSomething FAILED
    org.opentest4j.AssertionFailedError: expected: <true> but was: <false>
        at com.example.AppTest.testSomething(AppTest.java:15)

5 tests completed, 1 failed

> Task :test FAILED

FAILURE: Build failed with an exception.

BUILD FAILED in 3s
```

---

## 架構決策

### 選擇方案：建立 `src/cmds/java/` 模組（仿照 go/python/ruby）

理由：
- 與現有架構一致 — 每個語言生態系有獨立目錄
- Maven 和 Gradle 測試輸出需要 state machine 解析（同 pytest、minitest 模式）
- TOML 過濾器適合建置噪音，但測試結果解析需要程式碼邏輯

### 不選擇的方案

- ~~修改 `src/cmds/rust/runner.rs` 的 `extract_test_summary()` 加入 Java~~ — 該函式是 `rtk test <cmd>` 的 generic fallback，不適合放專屬解析
- ~~只擴展 TOML 過濾器~~ — TOML 只能做行級 strip/keep，無法做 state machine 式的段落解析

---

## 實作步驟

### 第 1 步：建立 Java 模組結構

**新增檔案：**
```
src/cmds/java/
  ├── mod.rs           # pub mod mvn_test; pub mod gradle_test;
  ├── mvn_test.rs      # Maven Surefire 測試過濾器
  └── gradle_test.rs   # Gradle 測試過濾器
```

**修改檔案：**
- `src/cmds/mod.rs` — 加入 `pub mod java;`

---

### 第 2 步：實作 Maven 測試過濾器

**檔案：** `src/cmds/java/mvn_test.rs`

**參考模式：** `src/cmds/python/pytest_cmd.rs`（state machine 解析）

**State Machine 設計：**
```
Header → TestRun → Failures → Results → Summary
```

**解析重點：**

| 狀態 | 匹配模式 | 動作 |
|------|---------|------|
| Header | `T E S T S` | 進入 TestRun |
| TestRun | `Running com.example.FooTest` | 記錄測試類別 |
| TestRun | `<<< FAILURE!` / `<<< ERROR!` | 記錄失敗，進入 Failures |
| Failures | stack trace（`at ...`、`Caused by:`） | 收集失敗詳情（限制深度） |
| Failures | 空行 | 回到 TestRun |
| Results | `Tests run: N, Failures: N, Errors: N, Skipped: N` | 解析摘要 |
| Summary | `BUILD FAILURE` / `BUILD SUCCESS` | 記錄結果 |

**過濾掉的噪音：**
- `[INFO] ---` 分隔線
- `[INFO] Building...`、`[INFO] Downloading...`、`[INFO] Downloaded...`
- Maven lifecycle 日誌（`[INFO] --- maven-surefire-plugin:...`）
- 空白 `[INFO]` 行
- stack trace 超過 5 行後截斷

**輸出格式（全部通過）：**
```
mvn test: 25 passed
```

**輸出格式（有失敗）：**
```
mvn test: 23 passed, 2 failed

Failures:
1. [FAIL] com.example.AppTest.testSomething
   AssertionFailedError: expected: <true> but was: <false>
   at AppTest.java:15

2. [FAIL] com.example.UserTest.testValidation
   NullPointerException
   at UserTest.java:42
```

**函式簽名：**
```rust
pub fn run(args: &[String], verbose: u8) -> Result<i32>
fn filter_surefire_output(output: &str) -> String
fn parse_surefire_summary(line: &str) -> (usize, usize, usize, usize)
```

---

### 第 3 步：實作 Gradle 測試過濾器

**檔案：** `src/cmds/java/gradle_test.rs`

**State Machine 設計：**
```
Header → TaskRun → TestResults → Failures → Summary
```

**解析重點：**

| 狀態 | 匹配模式 | 動作 |
|------|---------|------|
| Header | `> Task :test` 或 `> Task :app:test` | 進入 TestResults |
| TestResults | `ClassName > methodName PASSED` | 計數（不輸出） |
| TestResults | `ClassName > methodName FAILED` | 記錄失敗，進入 Failures |
| Failures | 縮排的 stack trace | 收集失敗詳情 |
| Failures | `N tests completed, N failed` | 解析摘要 |
| Summary | `BUILD FAILED` / `BUILD SUCCESSFUL` | 記錄結果 |

**過濾掉的噪音：**
- `> Configuring project`、`> Resolving dependencies`
- `> Task :xxx UP-TO-DATE` / `NO-SOURCE` / `FROM-CACHE`
- `Download(ing) http...`
- `Starting a Gradle Daemon`
- `FAILURE: Build failed with an exception.`（重複資訊）
- `* What went wrong:` / `* Try:` 段落

**輸出格式：**
```
gradle test: 25 passed

gradle test: 23 passed, 2 failed

Failures:
1. [FAIL] AppTest > testSomething
   AssertionFailedError: expected: <true> but was: <false>
   at AppTest.java:15
```

**函式簽名：**
```rust
pub fn run(args: &[String], verbose: u8) -> Result<i32>
fn filter_gradle_test_output(output: &str) -> String
```

---

### 第 4 步：註冊 CLI 命令

**修改：** `src/main.rs`

```rust
// 加入 import
use cmds::java::{mvn_test, gradle_test};

// 加入 Commands enum 變體
/// Maven test with compact output
Mvn {
    #[command(subcommand)]
    command: MvnCommands,
},

/// Gradle test with compact output
Gradle {
    #[command(subcommand)]
    command: GradleCommands,
},

// 加入子命令 enum
#[derive(Subcommand, Debug)]
enum MvnCommands {
    Test {
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        args: Vec<String>,
    },
    // 其他 mvn 子命令走 TOML passthrough
    #[command(external_subcommand)]
    Other(Vec<OsString>),
}

#[derive(Subcommand, Debug)]
enum GradleCommands {
    Test {
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        args: Vec<String>,
    },
    #[command(external_subcommand)]
    Other(Vec<OsString>),
}

// 加入 match 分支
Commands::Mvn { command } => match command {
    MvnCommands::Test { args } => mvn_test::run(&args, cli.verbose)?,
    MvnCommands::Other(args) => /* passthrough to TOML filter */,
},
Commands::Gradle { command } => match command {
    GradleCommands::Test { args } => gradle_test::run(&args, cli.verbose)?,
    GradleCommands::Other(args) => /* passthrough to TOML filter */,
},
```

---

### 第 5 步：更新 TOML 過濾器覆蓋範圍

**修改：** `src/filters/mvn-build.toml`

```diff
-match_command = "^mvn\\s+(compile|package|clean|install)\\b"
+match_command = "^mvn\\s+(compile|package|clean|install|verify)\\b"
```

> `mvn test` 不加入 TOML — 由專屬模組處理。`mvn verify`（含整合測試）走 TOML 建置過濾即可。

---

### 第 6 步：更新 Hook 改寫規則

**修改：** `src/discover/rules.rs`

```rust
// 現有（第 489 行）
RtkRule {
    pattern: r"^mvn\s+(compile|package|clean|install)\b",
    rtk_cmd: "rtk mvn",
    rewrite_prefixes: &["mvn"],
    category: "Build",
    savings_pct: 70.0,
    ...
},

// 新增
RtkRule {
    pattern: r"^mvn\s+test\b",
    rtk_cmd: "rtk mvn test",
    rewrite_prefixes: &["mvn"],
    category: "Test",
    savings_pct: 90.0,
    subcmd_savings: &[],
    subcmd_status: &[],
},
RtkRule {
    pattern: r"^(\.?/?)gradlew?\s+test\b",
    rtk_cmd: "rtk gradle test",
    rewrite_prefixes: &["gradle", "gradlew", "./gradlew"],
    category: "Test",
    savings_pct: 90.0,
    subcmd_savings: &[],
    subcmd_status: &[],
},
```

---

### 第 7 步：更新 `extract_test_summary()` fallback

**修改：** `src/cmds/rust/runner.rs:159`

在 `extract_test_summary()` 中加入 Maven/Gradle 偵測，讓 `rtk test mvn test` 也能受益：

```rust
let is_mvn = command.contains("mvn test") || command.contains("mvn verify");
let is_gradle = command.contains("gradle test") || command.contains("gradlew test");

// Maven Surefire
if is_mvn {
    if line.contains("Tests run:") && line.contains("Failures:") {
        result.push(line.to_string());
    }
    if line.contains("<<< FAILURE!") || line.contains("<<< ERROR!") {
        failures.push(line.to_string());
    }
}

// Gradle
if is_gradle {
    if line.contains("tests completed") {
        result.push(line.to_string());
    }
    if line.ends_with("FAILED") && !line.starts_with("BUILD") {
        failures.push(line.to_string());
    }
}
```

---

### 第 8 步：Hook 自動改寫（init.rs）

**修改：** `src/hooks/init.rs`

在 hook 改寫清單中加入：

```
mvn test → rtk mvn test
gradle test → rtk gradle test
./gradlew test → rtk gradle test
```

---

### 第 9 步：撰寫測試

每個過濾器至少需要以下測試（參考 `rake_cmd.rs` 的模式）：

**`mvn_test.rs` 測試：**
```rust
#[test] fn test_filter_surefire_all_pass()         // 全部通過 → 單行摘要
#[test] fn test_filter_surefire_with_failures()     // 有失敗 → 失敗清單 + 摘要
#[test] fn test_filter_surefire_with_errors()       // 有 Error → 同上
#[test] fn test_filter_surefire_multiple_classes()  // 多個測試類別
#[test] fn test_filter_surefire_no_tests()          // 無測試
#[test] fn test_filter_surefire_multi_module()      // Maven 多模組（多個 T E S T S 段落）
#[test] fn test_parse_surefire_summary()            // 摘要行解析
#[test] fn test_token_savings()                     // 驗證 >= 80% 節省率
```

**`gradle_test.rs` 測試：**
```rust
#[test] fn test_filter_gradle_all_pass()
#[test] fn test_filter_gradle_with_failures()
#[test] fn test_filter_gradle_with_errors()
#[test] fn test_filter_gradle_no_tests()
#[test] fn test_filter_gradle_multi_project()       // 多 subproject
#[test] fn test_filter_gradle_kotlin_dsl()          // ./gradlew 也要能匹配
#[test] fn test_token_savings()
```

---

### 第 10 步：更新 CLAUDE.md

在 CLAUDE.md 的命令列表中加入：

```markdown
### Java Test (90% savings)
rtk mvn test            # Maven Surefire failures only (90%)
rtk gradle test         # Gradle test failures only (90%)
```

---

## 修改檔案清單

| 檔案 | 動作 | 說明 |
|------|------|------|
| `src/cmds/java/mod.rs` | **新增** | Java 模組宣告 |
| `src/cmds/java/mvn_test.rs` | **新增** | Maven Surefire 過濾器 + 測試 |
| `src/cmds/java/gradle_test.rs` | **新增** | Gradle 測試過濾器 + 測試 |
| `src/cmds/mod.rs` | 修改 | 加入 `pub mod java;` |
| `src/main.rs` | 修改 | 註冊 Commands::Mvn、Commands::Gradle + match 分支 |
| `src/cmds/rust/runner.rs` | 修改 | `extract_test_summary()` 加入 mvn/gradle fallback |
| `src/discover/rules.rs` | 修改 | 加入 `mvn test`、`gradle test` 改寫規則 |
| `src/hooks/init.rs` | 修改 | Hook 改寫清單加入 mvn/gradle |
| `src/filters/mvn-build.toml` | 修改 | match_command 加入 `verify` |
| `CLAUDE.md` | 修改 | 命令列表加入 Java test |

---

## 預估效果

| 場景 | 原始 token | RTK 後 | 節省率 |
|------|-----------|--------|--------|
| `mvn test` 全部通過（50 個測試） | ~3,000 | ~30 | **99%** |
| `mvn test` 有 2 個失敗 | ~5,000 | ~300 | **94%** |
| `gradle test` 全部通過 | ~2,000 | ~25 | **99%** |
| `gradle test` 有 3 個失敗 | ~4,000 | ~400 | **90%** |

---

## 注意事項

1. **Maven 多模組專案** — `mvn test` 會有多個 `T E S T S` 段落，每個 module 一個。過濾器需要累加各 module 的結果，合併為一個摘要。
2. **Gradle 多 subproject** — `gradle test` 可能有多個 `> Task :subproject:test`，同理需累加。
3. **TestNG** — 非 JUnit 的 Java 測試框架，輸出格式不同（`Total tests run: N, Failures: N`）。第一版可不支援，但 state machine 設計應預留擴展點。
4. **`./gradlew` vs `gradle`** — 兩者輸出格式相同，只是命令名稱不同。`resolved_command` 需處理 `./gradlew` 路徑。
5. **Windows 上的 `gradlew.bat`** — 需確認 `Command::new("gradlew.bat")` 在 Windows 上能正常運作。
