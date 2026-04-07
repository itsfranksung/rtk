# Python 生態系過濾器（python-filters）

## 概述

RTK 的 Python 生態系過濾器涵蓋四個工具：Ruff（linter/formatter）、pytest（測試）、mypy（型別檢查）、pip/uv（套件管理）。每個過濾器執行底層指令、壓縮輸出、並透過 `runner::run_filtered` 或手動 `tracking::TimedExecution` 追蹤 token 節省量。

CLI 路由定義於 `src/main.rs` 中的 `Commands` enum：
- `Commands::Ruff { args }` → `ruff_cmd::run`
- `Commands::Pytest { args }` → `pytest_cmd::run`
- `Commands::Mypy { args }` → `mypy_cmd::run`
- `Commands::Pip { args }` → `pip_cmd::run`

---

## 業務規則

### 規則：Ruff 檢查過濾（ruff check）

當使用者執行 `rtk ruff` 或 `rtk ruff check` 時，過濾器應注入 `--output-format=json` 旗標（除非使用者已指定 `--output-format`），並解析 JSON 診斷結果。

#### 場景：無問題

- 當 ruff 回傳空 JSON 陣列 `[]`
- 則輸出 `Ruff: No issues found`

#### 場景：有問題

- 當 ruff 回傳含診斷項目的 JSON 陣列
- 則輸出摘要行 `Ruff: {N} issues in {M} files ({K} fixable)`
- 並顯示「Top rules」（依出現次數排序，最多 10 條規則）
- 並顯示「Top files」（依問題數排序，最多 10 個檔案），每個檔案下列出最多 3 條規則
- 當超過 10 個檔案時，則顯示 `... +{N} more files`
- 當有可修正的問題時，則顯示 hint：`Run ruff check --fix to auto-fix {N} issues`

#### 場景：子指令偵測

- 當 args 為空、第一個引數為 `check`、或第一個引數不是 `-` 開頭且不是 `format`/`version` 時，應視為 check 模式
- 當未提供位置引數（所有引數皆為旗標或含 `=`）時，應自動附加 `.` 作為掃描目標

#### 場景：JSON 解析失敗

- 當 JSON 解析失敗時，則回退顯示截斷後的原始輸出，並標註錯誤訊息

### 規則：Ruff 格式化過濾（ruff format）

當引數包含 `format` 時，進入格式化模式。

#### 場景：所有檔案已格式化

- 當輸出包含 `left unchanged` 且不含 `would reformat`
- 則輸出 `Ruff format: All files formatted correctly`

#### 場景：需要格式化的檔案

- 當輸出包含 `Would reformat:` 行
- 則列出需格式化的檔案（最多 10 個），並顯示已格式化的檔案數
- 並顯示 hint：`Run ruff format to format these files`

---

### 規則：Pytest 過濾

當使用者執行 `rtk pytest` 時，過濾器應自動注入 `--tb=short` 和 `-q` 旗標（除非使用者已指定）。工具偵測策略：優先使用 `pytest` 二進位，若不存在則回退至 `python -m pytest`。

#### 場景：全部通過

- 當所有測試通過時
- 則輸出 `Pytest: {N} passed`

#### 場景：無測試

- 當沒有收集到任何測試時
- 則輸出 `Pytest: No tests collected`

#### 場景：有失敗

- 當有測試失敗時
- 則輸出摘要行 `Pytest: {N} passed, {M} failed`（如有 skipped 則附加 `, {K} skipped`）
- 並於「Failures:」區塊顯示最多 5 個失敗項目
- 每個失敗項目顯示測試名稱及最多 3 行相關錯誤行（以 `>`、`E` 開頭或包含 `assert`、`error`、`.py:` 的行）
- 當超過 5 個失敗時，則顯示 `... +{N} more failures`

#### 場景：狀態機解析

- 過濾器使用四階段狀態機：`Header` → `TestProgress` → `Failures` → `Summary`
- 狀態轉換依 `===` 分隔線及關鍵字（`test session starts`、`FAILURES`、`short test summary`、`passed`/`failed`）觸發

---

### 規則：Mypy 過濾

當使用者執行 `rtk mypy` 時，過濾器解析 mypy 文字輸出。工具偵測策略：優先使用 `mypy` 二進位，若不存在則回退至 `python3 -m mypy`。輸出先經 `strip_ansi` 清除 ANSI 碼。

#### 場景：無問題

- 當輸出包含 `Success: no issues found` 或無任何錯誤被解析
- 則輸出 `mypy: No issues found`

#### 場景：有錯誤

- 當解析到錯誤時
- 則輸出摘要行 `mypy: {N} errors in {M} files`
- 當有 2 種以上不同的錯誤碼時，顯示「Top codes:」（最多 5 個，格式 `{code} ({N}x)`）
- 按錯誤數量降序列出每個檔案，每個錯誤顯示 `L{行號}: [{碼}] {訊息}`（訊息截斷至 120 字元）
- 所有檔案及所有錯誤皆被顯示（無上限截斷）

#### 場景：Note 延續行

- 當 note 行緊接在同檔案的 error 行之後時，應作為該 error 的上下文附加顯示
- 獨立的 note 行（無父 error 在同檔案）應作為 fileless 行處理

#### 場景：無檔案的錯誤

- 當錯誤行不符合 `file:line: severity: message` 格式但包含 `error:` 時
- 則作為 fileless 錯誤優先顯示（在分組檔案錯誤之前）

#### 場景：診斷正則

- 使用 `lazy_static!` 正則解析 `file.py:12: error: Message [error-code]` 及含 column 的變體 `file.py:12:5: error: ...`
- 支援 severity: `error`、`warning`、`note`

---

### 規則：Pip/UV 套件管理過濾

當使用者執行 `rtk pip` 時，過濾器自動偵測環境中是否有 `uv` 工具。若有則使用 `uv pip` 替代 `pip`。

#### 場景：list 子指令

- 當使用者執行 `rtk pip list` 時
- 則注入 `--format=json` 並解析套件列表
- 輸出摘要行 `pip list: {N} packages`
- 按首字母分組列出套件（每組最多 10 個，超出則顯示 `... +{N} more`）
- 當無套件時，輸出 `pip list: No packages installed`

#### 場景：outdated 子指令

- 當使用者執行 `rtk pip outdated` 時
- 則注入 `--outdated --format=json`
- 輸出摘要行 `pip outdated: {N} packages`
- 列出套件及版本升級資訊（格式 `{name} ({current} → {latest})`，最多 20 個）
- 當無過時套件時，輸出 `pip outdated: All packages up to date`
- 顯示 hint：`Run pip install --upgrade <package> to update`

#### 場景：其他子指令（install/uninstall/show 及未知指令）

- 當子指令為 `install`、`uninstall`、`show` 或未知指令時
- 則直接透傳（passthrough）原始輸出，不進行過濾

---

## 跨域依賴

| 依賴模組 | 用途 |
|----------|------|
| `core::runner::run_filtered` | 統一的指令執行、過濾、追蹤管線 |
| `core::tracking::TimedExecution` | pip 模組手動追蹤 token 節省 |
| `core::utils::resolved_command` | 跨平台指令路徑解析 |
| `core::utils::tool_exists` | 工具存在性偵測（pytest/mypy/uv） |
| `core::utils::strip_ansi` | ANSI 色碼清除（mypy） |
| `core::utils::truncate` | 長文字截斷 |
| `core::config::limits` | passthrough 最大字元數配置（ruff fallback） |
| `serde_json` | JSON 解析（ruff、pip） |
| `regex` + `lazy_static` | mypy 診斷行正則解析 |

## 關鍵程式碼路徑

| 檔案 | 職責 |
|------|------|
| `src/cmds/python/ruff_cmd.rs` | Ruff check JSON 過濾 + format 過濾 |
| `src/cmds/python/pytest_cmd.rs` | Pytest 狀態機過濾器 |
| `src/cmds/python/mypy_cmd.rs` | Mypy 錯誤分組過濾器 |
| `src/cmds/python/pip_cmd.rs` | Pip/UV 套件列表與過時套件過濾 |
| `src/cmds/python/mod.rs` | 模組 re-export（automod） |
| `src/main.rs` | Commands enum 路由（Ruff/Pytest/Mypy/Pip） |

<!-- @trace
source: reverse-engineered from code
updated: 2026-04-08
code:
  - src/cmds/python/ruff_cmd.rs
  - src/cmds/python/pytest_cmd.rs
  - src/cmds/python/mypy_cmd.rs
  - src/cmds/python/pip_cmd.rs
  - src/cmds/python/mod.rs
  - src/main.rs
-->
