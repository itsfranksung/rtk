# RTK 如何節省 Token — 完整說明

> 資料來源：https://github.com/rtk-ai/rtk 官方 README
> 整理日期：2026-04-08

---

## 一、RTK 是什麼

RTK（Rust Token Killer）是一個高效能 CLI 代理工具，能**減少 LLM 60-90% 的 token 消耗**。
單一 Rust 二進位檔，支援 100+ 指令，額外延遲 <10ms。

---

## 二、運作原理

```
  不使用 rtk：                                   使用 rtk：

  Claude  --git status-->  shell  -->  git       Claude  --git status-->  RTK  -->  git
    ^                                   |          ^                      |          |
    |        ~2,000 tokens (原始輸出)    |          |   ~200 tokens        | 過濾     |
    +-----------------------------------+          +------- (過濾後) ------+----------+
```

RTK 攔截命令輸出，透過四種策略壓縮後再傳回 LLM：

| 策略 | 說明 | 範例 |
|------|------|------|
| **Smart Filtering（智慧過濾）** | 移除噪音：註解、空白、樣板輸出 | `git push` 的進度條、物件計數 |
| **Grouping（分組彙整）** | 將同類項目聚合 | 檔案按目錄分組、錯誤按類型分組 |
| **Truncation（截斷保留）** | 保留有意義的上下文，刪除冗餘 | 測試只保留失敗項，成功項省略 |
| **Deduplication（去重計數）** | 重複的日誌行摺疊為一行 + 計數 | `[x3] Connection timeout` |

---

## 三、Token 節省統計（30 分鐘 Claude Code 工作階段）

| 操作 | 頻率 | 標準 token | RTK token | 節省 |
|------|------|-----------|-----------|------|
| `ls` / `tree` | 10x | 2,000 | 400 | **-80%** |
| `cat` / `read` | 20x | 40,000 | 12,000 | **-70%** |
| `grep` / `rg` | 8x | 16,000 | 3,200 | **-80%** |
| `git status` | 10x | 3,000 | 600 | **-80%** |
| `git diff` | 5x | 10,000 | 2,500 | **-75%** |
| `git log` | 5x | 2,500 | 500 | **-80%** |
| `git add/commit/push` | 8x | 1,600 | 120 | **-92%** |
| `cargo test` / `npm test` | 5x | 25,000 | 2,500 | **-90%** |
| `ruff check` | 3x | 3,000 | 600 | **-80%** |
| `pytest` | 4x | 8,000 | 800 | **-90%** |
| `go test` | 3x | 6,000 | 600 | **-90%** |
| `docker ps` | 3x | 900 | 180 | **-80%** |
| **合計** | | **~118,000** | **~23,900** | **-80%** |

> 估計值基於中型 TypeScript/Rust 專案。實際節省因專案大小而異。

---

## 四、前後對比範例

### 目錄列表

```
# ls -la（45 行，~800 tokens）              # rtk ls（12 行，~150 tokens）
drwxr-xr-x  15 user staff 480 ...         my-project/
-rw-r--r--   1 user staff 1234 ...         +-- src/ (8 files)
...                                        |   +-- main.rs
                                           +-- Cargo.toml
```

### Git 操作

```
# git push（15 行，~200 tokens）            # rtk git push（1 行，~10 tokens）
Enumerating objects: 5, done.               ok main
Counting objects: 100% (5/5), done.
Delta compression using up to 8 threads
...
```

### 測試輸出

```
# cargo test（失敗時 200+ 行）              # rtk test cargo test（~20 行）
running 15 tests                            FAILED: 2/15 tests
test utils::test_parse ... ok                 test_edge_case: assertion failed
test utils::test_format ... ok                test_overflow: panic at utils.rs:18
...
```

---

## 五、支援的命令總覽

### 檔案操作
```bash
rtk ls .                        # Token 優化的目錄樹
rtk read file.rs                # 智慧檔案讀取
rtk read file.rs -l aggressive  # 僅顯示函式簽名（去除函式體）
rtk smart file.rs               # 2 行啟發式程式碼摘要
rtk find "*.rs" .               # 精簡的搜尋結果
rtk grep "pattern" .            # 按檔案分組的搜尋結果
rtk diff file1 file2            # 精簡的 diff
```

### Git
```bash
rtk git status                  # 精簡狀態
rtk git log -n 10               # 單行 commit
rtk git diff                    # 精簡 diff
rtk git add                     # → "ok"
rtk git commit -m "msg"         # → "ok abc1234"
rtk git push                    # → "ok main"
rtk git pull                    # → "ok 3 files +10 -2"
```

### GitHub CLI
```bash
rtk gh pr list                  # 精簡 PR 列表
rtk gh pr view 42               # PR 詳情 + 檢查結果
rtk gh issue list               # 精簡 issue 列表
rtk gh run list                 # 工作流程執行狀態
```

### 測試框架
```bash
rtk test cargo test             # 僅顯示失敗（-90%）
rtk err npm run build           # 僅顯示錯誤/警告
rtk vitest run                  # Vitest 精簡（僅失敗）
rtk playwright test             # E2E 結果（僅失敗）
rtk pytest                      # Python 測試（-90%）
rtk go test                     # Go 測試（NDJSON，-90%）
rtk cargo test                  # Cargo 測試（-90%）
rtk rake test                   # Ruby minitest（-90%）
rtk rspec                       # RSpec 測試（JSON，-60%+）
```

### 建置與 Lint
```bash
rtk lint                        # ESLint 按規則/檔案分組
rtk lint biome                  # 支援其他 linter
rtk tsc                         # TypeScript 錯誤按檔案分組
rtk next build                  # Next.js 建置精簡
rtk prettier --check .          # 僅列出需格式化的檔案
rtk cargo build                 # Cargo 建置（-80%）
rtk cargo clippy                # Cargo clippy（-80%）
rtk ruff check                  # Python lint（JSON，-80%）
rtk golangci-lint run           # Go lint（JSON，-85%）
rtk rubocop                     # Ruby lint（JSON，-60%+）
```

### 套件管理
```bash
rtk pnpm list                   # 精簡的依賴樹
rtk pip list                    # Python 套件（自動偵測 uv）
rtk pip outdated                # 過期套件
rtk bundle install              # Ruby gems（去除 Using 行）
rtk prisma generate             # Schema 生成（無 ASCII 圖案）
```

### AWS
```bash
rtk aws sts get-caller-identity # 單行身分資訊
rtk aws ec2 describe-instances  # 精簡 instance 列表
rtk aws lambda list-functions   # 名稱/runtime/記憶體（去除密鑰）
rtk aws logs get-log-events     # 僅時間戳 + 訊息
rtk aws cloudformation describe-stack-events  # 失敗優先
rtk aws dynamodb scan           # 展開型別標註
rtk aws iam list-roles          # 去除 policy 文件
rtk aws s3 ls                   # 截斷 + tee 恢復
```

### 容器
```bash
rtk docker ps                   # 精簡容器列表
rtk docker images               # 精簡映像列表
rtk docker logs <container>     # 去重日誌
rtk docker compose ps           # Compose 服務
rtk kubectl pods                # 精簡 pod 列表
rtk kubectl logs <pod>          # 去重日誌
rtk kubectl services            # 精簡服務列表
```

### 資料與分析
```bash
rtk json config.json            # 僅結構不含值
rtk deps                        # 依賴摘要
rtk env -f AWS                  # 過濾後的環境變數
rtk log app.log                 # 去重日誌
rtk curl <url>                  # 自動偵測 JSON + schema
rtk wget <url>                  # 下載，去除進度條
rtk summary <long command>      # 啟發式摘要
rtk proxy <command>             # 原始穿透 + 追蹤
```

---

## 六、各類別節省率總覽

| 類別 | 命令 | 典型節省率 |
|------|------|-----------|
| 測試 | vitest, playwright, cargo test, pytest, go test | **90-99%** |
| 建置 | next build, tsc, lint, prettier, cargo build | **70-87%** |
| Git | status, log, diff, add, commit, push | **59-92%** |
| GitHub | gh pr, gh run, gh issue | **26-87%** |
| 套件管理 | pnpm, npm, npx, pip, bundle | **70-90%** |
| 檔案 | ls, read, grep, find | **60-80%** |
| 基礎設施 | docker, kubectl | **80-85%** |
| 網路 | curl, wget | **65-70%** |
| AWS | aws sts, ec2, lambda, logs | **70-85%** |

---

## 七、Token 節省分析工具

RTK 內建分析工具，可追蹤實際節省了多少 token：

```bash
rtk gain                        # 摘要統計
rtk gain --graph                # ASCII 圖表（最近 30 天）
rtk gain --history              # 最近命令歷史
rtk gain --daily                # 每日明細
rtk gain --all --format json    # JSON 匯出（適用於儀表板）

rtk discover                    # 找出錯過的節省機會
rtk discover --all --since 7    # 所有專案，最近 7 天

rtk session                     # 顯示最近 session 的 RTK 採用率
```

---

## 八、自動改寫 Hook

RTK 最有效的使用方式是透過 hook 自動改寫命令，LLM 完全不知道改寫發生：

```bash
rtk init -g                     # 安裝 hook + RTK.md（推薦）
rtk init -g --auto-patch        # 非互動式（CI/CD 用）
rtk init --show                 # 驗證安裝
rtk init -g --uninstall         # 移除
```

### Hook 改寫對照表

| 原始命令 | 改寫為 |
|---------|--------|
| `git status/diff/log/add/commit/push/pull` | `rtk git ...` |
| `gh pr/issue/run` | `rtk gh ...` |
| `cargo test/build/clippy` | `rtk cargo ...` |
| `cat/head/tail <file>` | `rtk read <file>` |
| `rg/grep <pattern>` | `rtk grep <pattern>` |
| `ls` | `rtk ls` |
| `vitest/jest` | `rtk vitest run` |
| `tsc` | `rtk tsc` |
| `eslint/biome` | `rtk lint` |
| `prettier` | `rtk prettier` |
| `playwright` | `rtk playwright` |
| `prisma` | `rtk prisma` |
| `ruff check/format` | `rtk ruff ...` |
| `pytest` | `rtk pytest` |
| `pip list/install` | `rtk pip ...` |
| `go test/build/vet` | `rtk go ...` |
| `golangci-lint` | `rtk golangci-lint` |
| `rake test` / `rails test` | `rtk rake test` |
| `rspec` / `bundle exec rspec` | `rtk rspec` |
| `rubocop` / `bundle exec rubocop` | `rtk rubocop` |
| `bundle install/update` | `rtk bundle ...` |
| `aws sts/ec2/lambda/...` | `rtk aws ...` |
| `docker ps/images/logs` | `rtk docker ...` |
| `kubectl get/logs` | `rtk kubectl ...` |
| `curl` | `rtk curl` |
| `pnpm list/outdated` | `rtk pnpm ...` |

> **注意：** Hook 僅對 Bash 工具呼叫生效。Claude Code 內建工具（如 `Read`、`Grep`、`Glob`）不經過 Hook，需使用 shell 命令或直接呼叫 `rtk` 指令。

---

## 九、支援的 AI 工具

| 工具 | 安裝命令 | 整合方式 |
|------|---------|---------|
| **Claude Code** | `rtk init -g` | PreToolUse hook（bash） |
| **GitHub Copilot（VS Code）** | `rtk init -g --copilot` | PreToolUse hook |
| **GitHub Copilot CLI** | `rtk init -g --copilot` | deny-with-suggestion |
| **Cursor** | `rtk init -g --agent cursor` | preToolUse hook（hooks.json） |
| **Gemini CLI** | `rtk init -g --gemini` | BeforeTool hook |
| **Codex** | `rtk init -g --codex` | AGENTS.md + RTK.md |
| **Windsurf** | `rtk init --agent windsurf` | .windsurfrules |
| **Cline / Roo Code** | `rtk init --agent cline` | .clinerules |
| **OpenCode** | `rtk init -g --opencode` | Plugin TS |
| **OpenClaw** | `openclaw plugins install ./openclaw` | Plugin TS |

---

## 十、Tee：完整輸出恢復機制

當命令失敗時，RTK 會保存完整的未過濾輸出，讓 LLM 可以讀取而不需重新執行：

```
FAILED: 2/15 tests
[full output: ~/.local/share/rtk/tee/1707753600_cargo_test.log]
```

設定（`~/.config/rtk/config.toml`）：

```toml
[tee]
enabled = true          # 失敗時保存原始輸出（預設：true）
mode = "failures"       # "failures"、"always" 或 "never"
max_files = 20          # 輪替上限
```

---

## 十一、全域旗標

```bash
-u, --ultra-compact    # ASCII 圖示、行內格式（額外節省 token）
-v, --verbose          # 增加詳細度（-v, -vv, -vvv）
```

---

## 十二、設定檔

路徑：`~/.config/rtk/config.toml`（macOS：`~/Library/Application Support/rtk/config.toml`）

```toml
[tracking]
database_path = "/path/to/custom.db"  # 預設：~/.local/share/rtk/history.db

[hooks]
exclude_commands = ["curl", "playwright"]  # 排除這些命令不自動改寫

[tee]
enabled = true          # 失敗時保存原始輸出（預設：true）
mode = "failures"       # "failures"、"always" 或 "never"
max_files = 20          # 輪替上限
```

---

## 十三、安裝方式

### Homebrew（推薦）
```bash
brew install rtk
```

### 快速安裝（Linux/macOS）
```bash
curl -fsSL https://raw.githubusercontent.com/rtk-ai/rtk/refs/heads/master/install.sh | sh
```

### Cargo（從原始碼編譯）
```bash
cargo install --git https://github.com/rtk-ai/rtk
```

### 預編譯二進位
從 [releases](https://github.com/rtk-ai/rtk/releases) 下載：
- macOS：`rtk-x86_64-apple-darwin.tar.gz` / `rtk-aarch64-apple-darwin.tar.gz`
- Linux：`rtk-x86_64-unknown-linux-musl.tar.gz` / `rtk-aarch64-unknown-linux-gnu.tar.gz`
- Windows：`rtk-x86_64-pc-windows-msvc.zip`

### 驗證安裝
```bash
rtk --version   # 應顯示版本號
rtk gain        # 應顯示 token 節省統計
```
