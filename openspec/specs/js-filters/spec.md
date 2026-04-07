# JavaScript 生態系過濾器（js-filters）

## 概述

RTK 的 JavaScript/TypeScript 生態系過濾器模組，位於 `src/cmds/js/`。涵蓋套件管理器（npm、pnpm）、測試框架（Vitest、Playwright）、編譯器（tsc）、建置工具（Next.js）、程式碼品質工具（ESLint/Biome、Prettier）及 ORM（Prisma）共 9 個指令過濾器。所有過濾器遵循 RTK 的三層解析架構（Tier 1 結構化解析 → Tier 2 正則退化 → Tier 3 原始透傳）及失敗回退原則。

---

## 1. npm 過濾器（`npm_cmd.rs`）

### 1.1 子指令路由

- 當第一個引數為已知 npm 子指令（共 74 個，含 `install`、`ci`、`list`、`audit`、`test` 等）時，直接傳遞不注入 `run`
- 當第一個引數為 `-` 開頭的旗標時，直接傳遞不注入 `run`
- 當第一個引數為 `run` 時，保留 `run` 並傳遞後續引數
- 當第一個引數不匹配上述條件時，自動注入 `run`（視為腳本名稱，例如 `rtk npm build` → `npm run build`）

### 1.2 過濾邏輯

`filter_npm_output` 函式逐行過濾：

- 移除以 `>` 開頭且包含 `@` 的行（npm 生命週期標頭）
- 移除 `npm WARN` 行
- 移除 `npm notice` 行
- 移除包含 `⸩` 或 `⸨` 的進度指示行，以及長度小於 10 且包含 `...` 的行
- 移除空行
- 當過濾後無剩餘行時，輸出 `"ok"`

### 1.3 環境變數

- 支援 `--skip-env` 全域旗標，設定 `SKIP_ENV_VALIDATION=1` 環境變數給子程序

### 1.4 執行方式

透過 `runner::run_filtered` 執行，使用預設 `RunOptions`。

---

## 2. pnpm 過濾器（`pnpm_cmd.rs`）

### 2.1 子指令

| 子指令 | 說明 | 解析策略 |
|--------|------|----------|
| `list` | 列出已安裝套件 | 三層解析（JSON → 文字提取 → 透傳） |
| `outdated` | 列出過期套件 | 三層解析（JSON → 文字提取 → 透傳） |
| `install` | 安裝套件 | 自訂過濾 |
| `build` | 建置 | 透傳（委派 `run_passthrough`） |
| `typecheck` | 型別檢查 | 委派 `tsc_cmd::run` |
| 其他 | 任意子指令 | 透傳（`run_passthrough`） |

### 2.2 list 解析器（`PnpmListParser`）

- **Tier 1**：對 `pnpm list --json` 輸出進行 JSON 反序列化（`PnpmListOutput` 結構），遞迴收集依賴樹
- **Tier 2**：以文字模式解析，跳過 box-drawing 字元（`│`、`├`、`└`）和 `Legend:` 行，以 `@` 分割套件名與版本
- **Tier 3**：截斷透傳
- 執行時自動注入 `--json` 旗標

### 2.3 outdated 解析器（`PnpmOutdatedParser`）

- **Tier 1**：JSON 反序列化（`PnpmOutdatedOutput`），比較 `current` 與 `latest` 計算過期數
- **Tier 2**：文字模式解析，跳過 box-drawing、表頭、Legend 行，解析空格分隔的四欄格式
- **Tier 3**：截斷透傳
- 執行時自動注入 `--format json` 旗標
- 當過濾結果為空時，輸出 `"All packages up-to-date"`

### 2.4 install 過濾

`filter_pnpm_install` 函式：

- 移除包含 `Progress`、`│`、`%` 的進度列
- 保留包含 `ERR`、`error`、`ERROR` 的錯誤行
- 僅保留包含 `packages in`、`dependencies`、`+`、`-` 的摘要行
- 當過濾後無剩餘行時，輸出 `"ok"`

### 2.5 安全驗證

- `is_valid_package_name` 驗證套件名稱：長度 1-214、不含 `..`、僅允許英數字及 `@`/`/`/`-`/`_`/`.`

### 2.6 格式化輸出

list 與 outdated 使用 `parser` 模組的 `TokenFormatter` trait，依 `FormatMode`（由 verbose 等級決定）格式化 `DependencyState` 結構。

---

## 3. Vitest 過濾器（`vitest_cmd.rs`）

### 3.1 執行方式

- 透過 `package_manager_exec("vitest")` 執行（自動偵測 pnpm/npm/yarn）
- 強制注入 `run`（非 watch 模式）和 `--reporter=json`
- 目標 token 節省：90-99.5%

### 3.2 解析器（`VitestParser`）

- **Tier 1**：JSON 反序列化（`VitestJsonOutput`），提取 `testResults` 中的失敗測試（`status == "failed"`），計算 duration
  - 支援帶前綴的 JSON 提取（pnpm 工作區前綴、dotenv 前綴），透過 `extract_json_object` 回退
- **Tier 2**：正則提取（僅在使用者覆蓋 `--reporter` 時觸發）
  - `TEST_FILES_RE`：匹配 `Test Files  N failed | N passed`
  - `TESTS_RE`：匹配 `Tests  N failed | N passed`
  - `DURATION_RE`：匹配 `Duration  N(ms|s)`
  - 失敗提取：尋找包含 `[x]` 或 `FAIL` 的行及後續縮排行
- **Tier 3**：截斷透傳

### 3.3 輸出結構

使用 `parser` 模組的 `TestResult` 結構，包含 `total`、`passed`、`failed`、`skipped`、`duration_ms`、`failures`（`Vec<TestFailure>`）。

### 3.4 失敗回復

支援 `tee_and_hint`：在退出碼非零時保存原始輸出並提供恢復提示。

---

## 4. ESLint/Biome 過濾器（`lint_cmd.rs`）

### 4.1 linter 偵測

- 自動剝離套件管理器前綴（`npx`、`bunx`、`pnpm`、`pnpm exec`、`yarn`）
- 偵測 linter 名稱：第一個非旗標、非路徑引數；預設為 `eslint`
- Python linter（`ruff`、`pylint`、`mypy`、`flake8`）使用 `resolved_command` 直接執行
- JS linter 使用 `package_manager_exec` 執行

### 4.2 自動注入格式旗標

| Linter | 注入旗標 |
|--------|----------|
| eslint | `-f json` |
| ruff | `check --output-format=json` |
| pylint | `--output-format=json2` |
| mypy | 無特殊旗標 |
| 其他 | 無特殊旗標 |

### 4.3 ESLint JSON 過濾（`filter_eslint_json`）

- 反序列化 `Vec<EslintResult>`，計算總錯誤數、警告數、影響檔案數
- 按規則分組統計（`HashMap<rule_id, count>`），顯示前 10 名規則
- 按檔案分組（依問題數降序），顯示前 10 個檔案，每檔案顯示前 3 條規則
- 超過 10 個檔案時顯示 `... +N more files`
- 路徑壓縮：`compact_path` 優先截取 `/src/` 或 `/lib/` 之後部分
- 無問題時輸出 `"ESLint: No issues found"`
- JSON 解析失敗時回退為截斷原始輸出

### 4.4 通用 linter 過濾（`filter_generic_lint`）

- 逐行偵測 `warning`（不區分大小寫）和 `error`（排除 `0 error`）
- 截斷每行至 100 字元，顯示前 20 條
- 超過 20 條時顯示 `... +N more issues`
- 無問題時輸出 `"Lint: No issues found"`

### 4.5 異常處理

- 偵測程序被信號終止（退出碼為 None）時，輸出異常終止警告及前 5 行 stderr

### 4.6 支援 tee_and_hint

在退出碼非零時保存原始輸出並提供恢復提示。

---

## 5. TypeScript 編譯器過濾器（`tsc_cmd.rs`）

### 5.1 執行方式

- 優先嘗試直接執行 `tsc`（`tool_exists` 檢查），不存在時回退至 `npx tsc`
- 透過 `runner::run_filtered` 執行，使用 `RunOptions::with_tee("tsc")`

### 5.2 過濾邏輯（`filter_tsc_output`）

使用 `lazy_static` 正則表達式：

```
^(.+?)\((\d+),(\d+)\):\s+(error|warning)\s+(TS\d+):\s+(.+)$
```

- 解析每行錯誤，提取檔案、行號、錯誤碼（`TSxxxx`）、訊息
- 收集後續縮排行作為上下文
- 按檔案分組，每檔案顯示所有錯誤（無數量限制）
- 按檔案錯誤數降序排列
- 錯誤碼統計摘要（前 5 名，單行格式）
- 訊息截斷至 120 字元
- 無錯誤且包含 `Found 0 errors` 時輸出 `"TypeScript: No errors found"`
- 無錯誤且不含上述字串時輸出 `"TypeScript compilation completed"`

---

## 6. Next.js 過濾器（`next_cmd.rs`）

### 6.1 執行方式

- 優先直接執行 `next`，不存在時回退至 `npx next`
- 自動注入 `build` 子指令
- 透過 `runner::run_filtered` 執行，使用預設 `RunOptions`

### 6.2 過濾邏輯（`filter_next_build`）

使用 `lazy_static` 正則表達式：

- **路由模式**：`^[○●◐λ✓]\s+(/[^\s]*)\s+(\d+(?:\.\d+)?)\s*(kB|B)` — 匹配路由行
- **Bundle 模式**：`^[○●◐λ✓]\s+([\w/\-\.]+)\s+(\d+(?:\.\d+)?)\s*(kB|B)\s+(\d+(?:\.\d+)?)\s*(kB|B)` — 匹配 bundle 大小

先 strip ANSI，然後逐行處理：

- 統計路由類型：`○` = static、`●`/`◐` = dynamic、`λ` = server
- 提取 bundle 資訊（路由 + 大小 + 總大小），計算百分比變化
- 偵測快取命中（`already optimized`、`Cache`、`Ready`）
- 計算警告和錯誤數
- 提取建置時間（正則 `(\d+(?:\.\d+)?)\s*(s|ms)`）

輸出格式：

- 標題 `Next.js Build`
- 路由摘要（N routes, N static, N dynamic）
- Bundle 列表（前 10 個，依大小降序，超過 10% 增量標記 `[warn]`）
- 建置時間、錯誤數、警告數

---

## 7. Prettier 過濾器（`prettier_cmd.rs`）

### 7.1 執行方式

- 透過 `package_manager_exec("prettier")` 執行
- 使用 `RunOptions::stdout_only()`（僅捕獲 stdout）

### 7.2 過濾邏輯（`filter_prettier_output`）

- 空或純空白輸出時返回 `"Error: prettier produced no output"`
- 偵測 check 模式（包含 `Checking formatting`）
- 識別需格式化的檔案：非空行、非 `Checking`/`All matched`/`Code style`/`[warn]`/`[error]` 開頭，且副檔名為 `.ts`/`.tsx`/`.js`/`.jsx`/`.json`/`.md`/`.css`/`.scss`
- 所有檔案已格式化時輸出 `"Prettier: All files formatted correctly"`
- check 模式：顯示前 10 個需格式化的檔案（編號列表），超過 10 個顯示 `... +N more files`
- write 模式：顯示格式化的檔案數

---

## 8. Playwright 過濾器（`playwright_cmd.rs`）

### 8.1 執行方式

- 偵測套件管理器（`detect_package_manager`），分別透過 `pnpm exec --`、`yarn exec --`、`npx --no-install --` 執行 `playwright`
- 僅在子指令為 `test` 時注入 `--reporter=json`，並過濾使用者的 `--reporter` 旗標避免衝突
- 非 `test` 子指令直接透傳引數
- 目標 token 節省：94%

### 8.2 解析器（`PlaywrightParser`）

- **Tier 1**：JSON 反序列化（`PlaywrightJsonOutput`），遞迴遍歷 `suites → specs → tests → results` 結構
  - `stats` 包含 `expected`（通過）、`unexpected`（失敗）、`skipped`、`duration`（浮點毫秒）
  - 失敗提取：尋找 `ok == false` 的 spec，找到 `status == "unexpected"` 的 execution，再找 `status == "failed"` 或 `"timedOut"` 的 attempt，取第一個 error message
- **Tier 2**：正則提取
  - `SUMMARY_RE`：匹配 `N passed|failed|flaky|skipped`
  - `DURATION_RE`：匹配 `(N)(ms|s|m)`
  - 失敗提取：匹配 `[×✗]` 後的 `.spec.tsx?` 檔案名
- **Tier 3**：截斷透傳

### 8.3 輸出結構

與 Vitest 共用 `TestResult` 結構。支援 `tee_and_hint` 失敗回復。

---

## 9. Prisma 過濾器（`prisma_cmd.rs`）

### 9.1 子指令

| 子指令 | 說明 |
|--------|------|
| `generate` | 產生 Prisma Client |
| `migrate dev` | 建立並套用遷移（支援 `--name`） |
| `migrate status` | 遷移狀態 |
| `migrate deploy` | 部署遷移 |
| `db push` | 推送 schema 至資料庫 |

### 9.2 執行方式

- 優先直接執行 `prisma`（`tool_exists` 檢查），不存在時回退至 `npx prisma`
- 失敗時直接輸出原始 stdout/stderr，不做過濾
- 目標 token 節省：88%

### 9.3 generate 過濾（`filter_prisma_generate`）

- 移除 ASCII art（`█`、`▀`、`▄`、`┌`、`└`、`│`）
- 提取 model、enum、type 數量（搜尋含 `generated`/`enum`/`type` 且包含數字的行）
- 提取輸出路徑（含 `node_modules` 和 `@prisma` 的行）
- 輸出格式：`Prisma Client generated` + 計數摘要 + 輸出路徑

### 9.4 migrate dev 過濾（`filter_migrate_dev`）

- 提取遷移名稱（包含 `202` 開頭的時間戳）
- 統計 `CREATE TABLE`、`ALTER TABLE`、`FOREIGN KEY`/`REFERENCES`、`CREATE INDEX`/`CREATE UNIQUE INDEX`
- 偵測 `applied` 或 `✓` 表示套用成功
- 輸出格式：遷移名稱 + 變更摘要（表格/關聯/索引數）+ 套用狀態

### 9.5 migrate status 過濾（`filter_migrate_status`）

- 統計含 `applied` 的行數和含 `pending`/`unapplied` 的行數
- 提取最新遷移名稱（`202` 開頭）
- 輸出：`Migrations: N applied, N pending` + 最新遷移名稱

### 9.6 migrate deploy 過濾（`filter_migrate_deploy`）

- 統計含 `applied`/`✓` 的行數
- 收集含 `error`/`ERROR` 的行（前 5 行）
- 成功：`N migration(s) deployed`；失敗：`[FAIL] Deployment failed:` + 錯誤行

### 9.7 db push 過濾（`filter_db_push`）

- 統計 `CREATE TABLE`、`ALTER`/`ADD COLUMN`、`DROP`
- 輸出：`Schema pushed to database` + 變更摘要

---

## 跨域依賴

### 共用基礎設施（`src/core/`）

| 模組 | 使用者 | 用途 |
|------|--------|------|
| `runner::run_filtered` | npm、tsc、next、prettier | 執行指令 + 過濾 + 追蹤 |
| `runner::run_passthrough` | pnpm（build、other） | 不過濾直接透傳 |
| `tracking::TimedExecution` | pnpm、vitest、playwright、prisma | 計時 + token 追蹤 |
| `utils::resolved_command` | 全部 | 跨平台指令解析 |
| `utils::package_manager_exec` | vitest、lint、prettier | 套件管理器偵測 + 執行 |
| `utils::tool_exists` | tsc、next、prisma | 工具存在性檢查 |
| `utils::strip_ansi` | vitest、next、playwright | ANSI 色碼移除 |
| `utils::truncate` | lint、tsc、next | 字串截斷 |
| `utils::detect_package_manager` | playwright | 套件管理器偵測 |
| `tee::tee_and_hint` | vitest、lint、playwright | 失敗時原始輸出保存 + 恢復提示 |
| `config::limits` | lint | 取得透傳最大字元數 |

### 解析器基礎設施（`src/parser/`）

| 型別 | 使用者 | 用途 |
|------|--------|------|
| `OutputParser` trait | pnpm、vitest、playwright | 三層解析標準介面 |
| `ParseResult<T>` | pnpm、vitest、playwright | Full/Degraded/Passthrough 結果 |
| `TestResult` / `TestFailure` | vitest、playwright | 測試結果共用結構 |
| `DependencyState` / `Dependency` | pnpm | 依賴狀態共用結構 |
| `TokenFormatter` trait | pnpm、vitest、playwright | 格式化輸出 |
| `FormatMode` | pnpm、vitest、playwright | 依 verbose 等級決定格式 |
| `extract_json_object` | vitest | 從帶前綴的輸出提取 JSON |
| `truncate_passthrough` | pnpm、vitest、playwright | Tier 3 截斷 |

### 跨模組委派

- `lint_cmd` → `ruff_cmd::filter_ruff_check_json`（Python ruff linter）
- `lint_cmd` → `mypy_cmd::filter_mypy_output`（Python mypy）
- `pnpm typecheck` → `tsc_cmd::run`（直接委派）

---

## 關鍵程式碼路徑

| 路徑 | 說明 |
|------|------|
| `src/cmds/js/mod.rs` | 模組定義（`automod::dir!`） |
| `src/cmds/js/npm_cmd.rs` | npm 過濾器（子指令路由 + 輸出過濾） |
| `src/cmds/js/pnpm_cmd.rs` | pnpm 過濾器（list/outdated/install + 三層解析） |
| `src/cmds/js/vitest_cmd.rs` | Vitest 過濾器（JSON/regex 雙層 + 帶前綴提取） |
| `src/cmds/js/lint_cmd.rs` | ESLint/Biome/Pylint 統一入口（多 linter 偵測 + 分派） |
| `src/cmds/js/tsc_cmd.rs` | TypeScript 編譯器過濾（正則逐行 + 按檔案分組） |
| `src/cmds/js/next_cmd.rs` | Next.js 建置過濾（路由統計 + bundle 分析） |
| `src/cmds/js/prettier_cmd.rs` | Prettier 過濾（check/write 模式偵測） |
| `src/cmds/js/playwright_cmd.rs` | Playwright E2E 過濾（JSON suite 遞迴 + regex 回退） |
| `src/cmds/js/prisma_cmd.rs` | Prisma ORM 過濾（generate/migrate/db-push 分派） |
| `src/main.rs` | Commands enum 路由（Npm/Pnpm/Vitest/Tsc/Next/Lint/Prettier/Playwright/Prisma） |
