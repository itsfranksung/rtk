# 系統工具過濾器（system-filters）

**能力域**：`src/cmds/system/`
**版本**：從現有程式碼反推，2026-04-08
**狀態**：已實作行為記錄

## 概述

系統工具過濾器群組負責將常見系統指令（ls、tree、grep、find、wc 等）的輸出壓縮為 LLM 友好的精簡格式。所有模組共享相同的設計原則：執行原生指令、過濾輸出、追蹤 token 節省量、失敗時回退為原始輸出。

模組清單：`ls`、`tree`、`read`、`grep_cmd`、`find_cmd`、`wc_cmd`、`env_cmd`、`json_cmd`、`log_cmd`、`deps`、`summary`、`format_cmd`、`local_llm`、`constants`

---

## 業務規則

### BR-01：ls 指令過濾（`ls.rs`）

1. 無論使用者傳入何種旗標，一律強制加入 `-la` 旗標；使用者重複的 `-l`、`-a`、`-h` 旗標會被去重。
2. 輸出格式為精簡兩區塊：目錄優先列出（附 `/` 後綴），檔案次之（附人類可讀大小）。
3. 過濾掉 `total` 行、`.` 與 `..` 條目。
4. 當未傳入 `-a`/`--all` 時，應過濾 `NOISE_DIRS` 常數中列出的噪音目錄。
5. 檔案大小以 `B`/`K`/`M` 格式顯示（閾值：1024 → K、1,048,576 → M）。
6. 摘要行（`Summary: N files, M dirs (副檔名統計)`）僅在 TTY 互動模式顯示；當輸出被 pipe 時則省略。
7. 副檔名統計最多顯示前 5 種，超過則顯示 `+N more`。
8. 空目錄輸出 `(empty)`。
9. 檔名含空格時正確處理（取第 9 欄以後所有欄位合併）。
10. 符號連結（`l` 開頭）視為檔案處理。

### BR-02：tree 指令過濾（`tree.rs`）

1. 執行前檢查 `tree` 指令是否存在；不存在時報錯並提示各平台安裝方式。
2. 當使用者未傳入 `-a`/`--all` 且未傳入 `-I` 時，自動注入 `-I` 旗標排除 `NOISE_DIRS`（以 `|` 連接）。
3. 過濾掉 tree 輸出尾端的摘要行（含 `director` 且含 `file` 的行）。
4. 移除尾端空行。
5. 保留樹狀結構字元（`├──`、`│`、`└──`）。

### BR-03：read 檔案讀取過濾（`read.rs`）

1. 支援檔案路徑讀取與 stdin 讀取兩種模式。
2. 根據副檔名自動偵測語言（`Language::from_extension`），stdin 使用 `Unknown`。
3. 支援三級過濾等級：`none`（預設，完整內容）、`minimal`、`aggressive`，由 `core::filter` 模組執行。
4. 安全機制：當過濾後內容為空但原始內容非空時，回退為原始內容並在 stderr 發出警告。
5. `--max-lines` 與 `--tail-lines` 互斥：
   - `--max-lines`：使用 `filter::smart_truncate` 進行智慧截斷（考慮語言）。
   - `--tail-lines`：取最後 N 行，保留原始的尾端換行符。
6. `-n`/`--line-numbers`：以 `{行號} │ {內容}` 格式輸出，行號右對齊。
7. 支援多檔案串接讀取。
8. 重複指定 stdin（`-`）時在 stderr 發出警告。

### BR-04：grep 搜尋過濾（`grep_cmd.rs`）

1. 優先使用 `rg`（ripgrep），失敗時回退為 `grep -rn`。
2. 一律傳入 `-n`（行號）與 `--no-heading` 給 rg。
3. BRE 相容：將 `\|` 轉換為 `|`，以適配 rg 的 PCRE 風格正規表達式。
4. grep 的 `-r`/`--recursive` 旗標會被靜默移除（rg 預設遞迴；rg 的 `-r` 意為 `--replace`）。
5. 結果按檔案分組，格式為：
   ```
   N matches in MF:

   [file] 路徑 (數量):
     行號: 內容
   ```
6. 每檔案最多顯示 `config::limits().grep_max_per_file` 行，超過顯示 `+N`。
7. 總結果上限由 `--max`（預設 200）控制。
8. 長行處理：
   - 超過 `--max-len`（預設 80）字元時截斷。
   - 截斷時以 pattern 位置為中心，前後各取約 1/3 的 max_len。
   - 正確處理多位元組字元（以 char 為單位計算）。
9. `--context-only` 模式：僅顯示 pattern 前後 20 字元的上下文。
10. 路徑壓縮：超過 50 字元的路徑壓縮為 `首段/.../倒數第二段/檔名`。
11. 無結果時輸出 `0 matches for 'pattern'`。
12. 退出碼 2（語法錯誤）時在 stderr 顯示錯誤訊息。

### BR-05：find 檔案搜尋過濾（`find_cmd.rs`）

1. 使用 `ignore` crate 的 `WalkBuilder`，自動尊重 `.gitignore`。
2. 自動跳過隱藏檔案/目錄。
3. 支援兩種語法：
   - **原生 find 語法**：`find [path] -name "*.rs" -type f -maxdepth 3 -iname ...`
   - **RTK 簡潔語法**：`find <pattern> [path] [-m max] [-t type]`
4. 自動偵測語法：當引數含 `-name`、`-type`、`-maxdepth`、`-iname` 時使用原生語法。
5. 不支援複合謂詞與動作（`-not`、`!`、`-or`、`-exec`、`-delete`、`-print0`、`-size`、`-mtime` 等），遇到時報錯並建議使用原生 `find`。
6. 內建 glob 比對引擎，支援 `*` 與 `?` 萬用字元。
7. `-iname` 啟用不區分大小寫比對。
8. Pattern 為 `.` 時視為 `*`（比對全部）。
9. 結果按目錄分組：
   ```
   NF MD:

   目錄/ 檔名1 檔名2
   ```
10. 目錄路徑超過 50 字元時截斷為 `...最後47字元`。
11. `--max` 預設 50 筆，超過顯示 `+N more`。
12. 當副檔名超過 1 種時，尾端附加副檔名摘要：`ext: .rs(5) .toml(2)`（最多 5 種）。

### BR-06：wc 字數統計過濾（`wc_cmd.rs`）

1. 偵測 wc 模式：Full（預設 3 欄）、Lines（`-l`）、Words（`-w`）、Bytes（`-c`）、Chars（`-m`）、Mixed（多旗標組合如 `-lw`）。
2. 單一檔案輸出：
   - Full 模式：`30L 96W 978B`
   - 單旗標模式：僅數字（如 `30`）
   - Mixed 模式：數字部分，去除檔案路徑
3. 多檔案輸出：
   - 偵測並去除共同路徑前綴。
   - `total` 行以 `Σ` 符號替代。
4. 支援合併旗標（如 `-lw`）與分離旗標（如 `-l -w`）的偵測。

### BR-07：env 環境變數過濾（`env_cmd.rs`）

1. 自動分類為 5 個群組：PATH 變數、Language/Runtime、Cloud/Services、Tools、Other。
2. 敏感值遮罩：當變數名含 `key`、`secret`、`password`、`token`、`credential`、`auth`、`private`、`api_key`、`apikey`、`access_key`、`jwt` 時，顯示前 2 字元 + `****` + 末 2 字元（4 字元以下全部遮罩）。
3. `--show-all` 旗標可顯示完整敏感值。
4. `--filter` 旗標依變數名進行不區分大小寫的子字串比對。
5. PATH 變數特別處理：拆分為多行，最多顯示前 5 個路徑，超過顯示 `+N more`。
6. 長值（超過 100 字元）截斷為前 50 字元加 `... (N chars)`。
7. Other 群組最多顯示 20 項，超過顯示 `+N more`。
8. 未指定 filter 時顯示摘要行：`Total: N vars (showing M relevant)`。
9. 未指定 filter 時，Other 群組僅顯示「有趣」的變數（HOME、USER、LANG、LC_*、TZ、PWD、OLDPWD）。

### BR-08：json JSON 過濾（`json_cmd.rs`）

1. 副檔名驗證：拒絕 `.toml`、`.yaml`/`.yml`、`.xml`、`.csv`、`.ini`、`.env`、`.txt` 檔案，並建議使用 `rtk read`；`Cargo.toml` 額外提示使用 `rtk deps`。
2. 兩種模式：
   - **精簡模式**（預設）：保留值，長字串（>80 字元）截斷為 77 字元加 `...`。陣列超過 5 元素則顯示首元素加 `+N more`。物件鍵排序後最多顯示 21 個。
   - **Schema 模式**（`--schema`）：僅顯示型別（`string`、`int`、`float`、`bool`、`null`、`url`、`date?`），不顯示值。長字串標註長度 `string[N]`。陣列標註元素數 `(N)`。物件鍵最多顯示 16 個。
3. `--depth`（預設 5）控制最大遞迴深度，超過顯示 `...`。
4. 支援 stdin 輸入。

### BR-09：log 日誌過濾（`log_cmd.rs`）

1. 支援檔案與 stdin 兩種輸入。
2. 日誌行分三類：error（含 `error`/`fatal`/`panic`）、warn（含 `warn`）、info（含 `info`），比對不區分大小寫。
3. 去重機制：透過正規化後的行作為鍵去重。正規化步驟：
   - 移除時間戳（`YYYY-MM-DD HH:MM:SS` 格式）
   - UUID 替換為 `<UUID>`
   - 十六進制數替換為 `<HEX>`
   - 4 位以上數字替換為 `<NUM>`
   - 檔案路徑替換為 `<PATH>`
4. 所有正規表達式使用 `lazy_static!` 編譯一次。
5. 輸出格式：
   - 摘要：`[error] N errors (M unique)`、`[warn]`、`[info]`
   - `[ERRORS]` 區塊：按出現次數降序排列，最多 10 個，重複的標註 `[xN]`，超過 100 字元截斷。
   - `[WARNINGS]` 區塊：最多 5 個，格式同上。
6. 提供 `run_stdin_str` 公開函數供其他模組呼叫。

### BR-10：deps 依賴分析（`deps.rs`）

1. 掃描目錄下的依賴宣告檔案，支援：
   - **Cargo.toml**：解析 `[dependencies]` 與 `[dev-dependencies]`，顯示套件名與版本。
   - **package.json**：解析 `dependencies`（含版本）與 `devDependencies`（僅名稱）。
   - **requirements.txt**：解析套件名與版本約束。
   - **pyproject.toml**：解析 `dependencies` 陣列。
   - **go.mod**：解析 module 名、Go 版本與 require 區塊。
2. 各類型的顯示上限：
   - Cargo dependencies：10 個、dev：5 個
   - package.json dependencies：10 個、devDependencies：5 個
   - requirements.txt：15 個
   - pyproject.toml：10 個
   - go.mod：10 個
3. 超過上限顯示 `... +N more`。
4. 同一目錄下可同時存在多種專案類型，全部輸出。
5. 無依賴檔案時輸出提示訊息。

### BR-11：summary 摘要產生（`summary.rs`）

1. 執行使用者指定的指令（透過 shell），合併 stdout 與 stderr。
2. 自動偵測輸出類型（依優先順序）：
   - **TestResults**：指令含 `test` 或輸出含 `passed` 和 `failed`
   - **BuildOutput**：指令含 `build`/`compile` 或輸出含 `compiling`
   - **LogOutput**：輸出含 `error:`/`warn:`/`[info]`
   - **JsonOutput**：輸出以 `{` 或 `[` 開頭
   - **ListOutput**：每行少於 200 字元且少於 10 個空白分隔欄位
   - **Generic**：以上皆不符合
3. 各類型的摘要策略：
   - Test：提取 passed/failed/skipped 計數，列出最多 5 個失敗項
   - Build：計數 errors/warnings/compiled 項目
   - Log：計數 error/warn/info
   - JSON：解析結構，顯示 Array 長度或 Object 前 10 個 key
   - List：最多 10 項加 `+N more`
   - Generic：前 5 行 + `...` + 末 3 行

### BR-12：format 格式化指令（`format_cmd.rs`）

1. 自動偵測格式化工具（依優先順序）：
   - 第一引數為已知格式化器名稱（`prettier`/`black`/`ruff`/`biome`）時直接使用
   - `pyproject.toml` 含 `[tool.black]` → black
   - `pyproject.toml` 含 `[tool.ruff.format]` 或 `[tool.ruff]` → ruff
   - 存在 `package.json` 或 `.prettierrc*` → prettier
   - 以上皆不符合 → ruff
2. 格式化器特殊處理：
   - black：自動注入 `--check`（除非使用者已帶 `--check` 或 `--diff`）
   - ruff：自動注入 `format` 子指令（除非使用者已帶）
3. 當所有引數皆為旗標（以 `-` 開頭）時，自動附加 `.` 作為目標路徑。
4. 輸出轉交對應過濾器（prettier → `prettier_cmd::filter_prettier_output`、ruff → `ruff_cmd::filter_ruff_format`、black → 內建 `filter_black_output`）。
5. black 過濾輸出：
   - 全部格式化通過：`Format (black): All files formatted (N files checked)`
   - 需要格式化：列出最多 10 個檔案，附提示 `Run 'black .' to format these files`
   - 路徑壓縮：保留 `src/`、`lib/`、`tests/` 等有意義的前綴

### BR-13：local_llm 本地 LLM 摘要（`local_llm.rs`）

1. 純啟發式分析，不依賴外部模型。
2. 輸出固定兩行：
   - 第一行：語言類型 + 組件統計（fn/struct/trait 數量）+ 行數
   - 第二行：關鍵依賴 + 偵測到的模式 + 主要函式名
3. 支援語言偵測：Rust、Python、JavaScript、TypeScript、Go、C、C++、Java、Ruby、Shell。
4. 提取項目：
   - 匯入（排除標準函式庫：Rust 的 std/core/alloc、Python 的 os/sys/re/json/typing）
   - 函式（排除 test_* 開頭、main、new）
   - 結構體/類別/列舉
   - Trait/Interface
5. 偵測模式：async/await、trait impl、derive、error handling、tests、dyn dispatch（Rust）；dataclass、OOP（Python）；React hooks、ES modules（JS/TS）。

### BR-14：噪音目錄常數（`constants.rs`）

`NOISE_DIRS` 包含 27 個項目，被 `ls` 與 `tree` 模組共用：
`node_modules`、`.git`、`target`、`__pycache__`、`.next`、`dist`、`build`、`.cache`、`.turbo`、`.vercel`、`.pytest_cache`、`.mypy_cache`、`.tox`、`.venv`、`venv`、`env`、`.env`、`coverage`、`.nyc_output`、`.DS_Store`、`Thumbs.db`、`.idea`、`.vscode`、`.vs`、`*.egg-info`、`.eggs`

---

## 跨域依賴

| 模組 | 依賴的核心元件 | 說明 |
|------|---------------|------|
| 全部模組 | `core::tracking::TimedExecution` | 追蹤指令執行時間與 token 節省量（SQLite） |
| ls、tree、wc、grep | `core::runner::run_filtered` | 統一的指令執行 + 過濾 + 追蹤管線 |
| ls、tree、wc、grep、format | `core::utils::resolved_command` | 解析指令的完整路徑 |
| read | `core::filter::{get_filter, smart_truncate, FilterLevel, Language}` | 語言感知的程式碼過濾引擎 |
| local_llm | `core::filter::Language` | 語言偵測（`from_extension`） |
| grep | `core::config::limits()` | 取得 `grep_max_per_file` 設定值 |
| summary | `core::utils::truncate` | 字串截斷工具 |
| find | `ignore` crate（`WalkBuilder`） | .gitignore 感知的檔案走訪 |
| json | `serde_json` | JSON 解析 |
| deps（package.json） | `serde_json` | package.json 解析 |
| format | `prettier_cmd`、`ruff_cmd` | 委派給 JS 與 Python 生態系的過濾器 |
| format | `core::utils::package_manager_exec` | 使用專案的套件管理器執行指令 |
| ls、tree | `constants::NOISE_DIRS` | 共用噪音目錄清單 |

---

## 關鍵程式碼路徑

### 指令路由（`main.rs`）

```
Commands::Ls { args }       → ls::run(&args, verbose)
Commands::Tree { args }     → tree::run(&args, verbose)
Commands::Read { files, level, max_lines, tail_lines, line_numbers }
                            → read::run() / read::run_stdin()（逐檔迴圈）
Commands::Grep { pattern, path, max_len, max, context_only, file_type, extra_args, .. }
                            → grep_cmd::run()
Commands::Find { args }     → find_cmd::run_from_args(&args, verbose)
Commands::Wc { args }       → wc_cmd::run(&args, verbose)
Commands::Env { filter, show_all }
                            → env_cmd::run(filter, show_all, verbose)
Commands::Json { file, depth, schema }
                            → json_cmd::run() / json_cmd::run_stdin()
Commands::Log { file }      → log_cmd::run_file() / log_cmd::run_stdin()
Commands::Deps { path }     → deps::run(&path, verbose)
Commands::Summary { command }
                            → summary::run(&command.join(" "), verbose)
Commands::Format { args }   → format_cmd::run(&args, verbose)
Commands::Smart { file, model, force_download }
                            → local_llm::run(&file, &model, force_download, verbose)
```

### 過濾管線（典型流程）

```
main.rs 路由
  → 模組::run()
    → resolved_command() 建立 Command
    → runner::run_filtered(cmd, name, args, filter_fn, options)
      → 執行指令，捕獲 stdout/stderr
      → filter_fn(raw_output) → filtered_output
      → tracking::record(name, raw, filtered)
      → print!(filtered)
      → 回傳 exit code
```

### 直接執行管線（read、env、deps、json、log、local_llm）

```
main.rs 路由
  → 模組::run()
    → TimedExecution::start()
    → 讀取檔案/環境/stdin
    → 過濾邏輯
    → print!(output)
    → timer.track(raw_cmd, rtk_cmd, raw, filtered)
```
