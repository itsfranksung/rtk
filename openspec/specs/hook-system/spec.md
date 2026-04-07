# Hook 系統（Hook System）

## 概述

Hook 系統負責將 RTK 整合到 AI 編碼代理（Claude Code、Copilot、Gemini CLI、Cursor、Windsurf、Cline、OpenCode、Codex）中，使代理執行的 shell 指令自動透過 RTK 路由。涵蓋 hook 安裝（init）、指令改寫（rewrite）、即時 hook 處理（hook_cmd）、狀態偵測（hook_check）、完整性驗證（integrity/verify）、以及專案信任管理（trust）。

## 業務規則

### BR-1：rtk init 指令

- 應支援多種安裝模式：預設模式、hook-only 模式、claude-md 模式、codex 模式
- 應支援多種代理目標：Claude Code（預設）、OpenCode（`--opencode`）、Cursor（`--agent cursor`）、Windsurf（`--agent windsurf`）、Cline（`--agent cline`）、Codex（`--codex`）
- 當提供 `--global`（`-g`）旗標時，應安裝至全域路徑（`~/.claude/`）
- 當未提供 `--global` 時，應安裝至當前專案目錄
- OpenCode、Cursor、Windsurf 為全域專用，未帶 `-g` 時應報錯
- Codex 模式與 `--opencode`、`--claude-md`、`--hook-only`、`--auto-patch`、`--no-patch` 互斥

### BR-2：Hook 腳本安裝

- hook 腳本從編譯時嵌入的內容寫入 `~/.claude/hooks/rtk-rewrite.sh`
- 在 Unix 系統上應設定 0o755 執行權限
- 安裝為冪等操作：當現有內容與嵌入內容相同時，應跳過寫入
- 安裝後應立即呼叫 `integrity::store_hash()` 儲存 SHA-256 基線

### BR-3：settings.json 修補

- 應支援三種修補模式：Ask（預設，提示 [y/N]）、Auto（`--auto-patch`，無提示）、Skip（`--no-patch`，僅輸出手動指示）
- 修補結果分四種：Patched（成功新增）、AlreadyPresent（已存在）、Declined（使用者拒絕）、Skipped（跳過模式）
- 修補內容為 `settings.json` 中的 `hooks.preToolUse` 陣列項目

### BR-4：RTK 感知文件

- 預設模式應在 Claude 目錄下寫入精簡版 RTK 感知指示（`RTK.md`）
- 應在 `CLAUDE.md` 中插入 `@RTK.md` 引用（若尚未存在）
- `--claude-md` 模式則直接將完整指示嵌入 `CLAUDE.md`
- Codex 模式應寫入 `AGENTS.md` 中的 Codex 專用精簡版指示
- Gemini 模式應寫入 `GEMINI.md`

### BR-5：TOML 過濾範本

- `rtk init` 應在專案目錄建立 `.rtk/filters.toml`（若不存在），內含註解範例
- 全域模式應在 `~/.config/rtk/` 下建立 `filters.toml` 全域範本
- 寫入使用原子操作（tempfile + rename）以防止中斷時損壞

### BR-6：rtk rewrite 指令

- 當輸入為支援的指令時，應將 RTK 等效指令寫入 stdout 並以 exit code 0 結束
- 當輸入為不支援的指令時，應以 exit code 1 結束（透通）
- 當 deny 規則匹配時，應以 exit code 2 結束（讓 Claude Code 原生拒絕）
- 當 ask 規則匹配時，應將改寫結果寫入 stdout 並以 exit code 3 結束（由 Claude Code 提示）
- 安全規則：deny/ask 檢查應在改寫之前執行
- 應從 `config.toml` 載入 `hooks.exclude_commands` 排除清單

### BR-7：Copilot Hook 處理（hook_cmd）

- 應從 stdin 讀取 JSON，自動偵測 VS Code 格式（snake_case）與 Copilot CLI 格式（camelCase）
- VS Code 格式辨識：`tool_name` 為 `runTerminalCommand`、`Bash` 或 `bash`，指令在 `tool_input.command`
- Copilot CLI 格式辨識：`toolName` 為 `bash`，指令在 `toolArgs`（JSON 編碼字串）
- 非 Bash 工具或未知格式應靜默透通（PassThrough）
- 含 heredoc（`<<`）的指令不應改寫
- 已為 `rtk` 前綴的指令不應改寫（回傳 None）
- VS Code 處理：
  - Allow verdict：輸出 `permissionDecision: "allow"` + `updatedInput`
  - Ask/Default verdict：輸出 `permissionDecision: "ask"` + `updatedInput`
  - Deny verdict：靜默透通（不改寫）
- Copilot CLI 處理：輸出 `permissionDecision: "deny"` 含建議訊息

### BR-8：Gemini Hook 處理

- 應從 stdin 讀取 JSON，辨識 `tool_name: "run_shell_command"`
- 非 shell 指令或空指令應回傳 `{"decision":"allow"}`
- Deny 規則匹配時回傳 `{"decision":"deny","reason":"Blocked by RTK permission rule"}`
- 支援的指令回傳改寫後的指令（`hookSpecificOutput.tool_input.command`）
- 不支援的指令回傳 allow
- 環境變數前綴（如 `RUST_LOG=debug`）應保留

### BR-9：Hook 狀態偵測

- `hook_check::status()` 回傳三種狀態：Ok、Outdated、Missing
- 當使用者未安裝 Claude Code（`~/.claude/` 不存在）時，應回傳 Ok（不適用）
- 版本偵測透過 hook 檔案前 5 行的 `# rtk-hook-version: N` 標籤
- 當前版本為 3；低於此版本視為 Outdated；無標籤視為版本 0
- `maybe_warn()` 應每日最多警告一次（透過 marker 檔案限流）
- 警告輸出至 stderr，不阻塞啟動

### BR-10：SHA-256 完整性驗證

- hook 安裝時應計算 SHA-256 並儲存至 `.rtk-hook.sha256`
- hash 檔案格式相容 `sha256sum -c`：`<64 hex>  <filename>\n`
- Unix 上 hash 檔案應設為唯讀（0o444）
- `verify_hook_at()` 回傳五種狀態：
  - `Verified`：hash 匹配
  - `Tampered`：hash 不匹配（含 expected 與 actual）
  - `NoBaseline`：hook 存在但無 hash 檔案
  - `NotInstalled`：hook 與 hash 檔案皆不存在
  - `OrphanedHash`：hash 存在但 hook 被刪除

### BR-11：rtk verify 指令

- 應解析 hook 路徑（`~/.claude/hooks/rtk-rewrite.sh`）與 hash 路徑
- Verified 時輸出 `PASS` + SHA-256 + 路徑
- Tampered 時輸出 `FAIL` + 預期/實際 hash + 修復指示，exit code 1
- NoBaseline 時輸出 `WARN` + 建立基線指示
- NotInstalled 時輸出 `SKIP` + 安裝指示
- OrphanedHash 時在 stderr 輸出 `WARN` + 重新安裝指示

### BR-12：執行時完整性閘道

- `runtime_check()` 在操作指令啟動時呼叫
- Verified 與 NotInstalled：靜默通過
- NoBaseline：靜默通過（向下相容未重新安裝的使用者）
- Tampered：在 stderr 輸出錯誤訊息並以 exit code 1 終止，不執行指令
- OrphanedHash：在 stderr 輸出警告，繼續執行

### BR-13：專案信任管理

- 專案本地 TOML 過濾器（`.rtk/filters.toml`）採用「信任後載入」模型
- 未信任的過濾器應被跳過（非「載入並警告」）
- 信任儲存在 `~/.local/share/rtk/trusted_filters.json`
- 信任以規範化絕對路徑為鍵、SHA-256 hash 為值
- 當檔案內容變更時，信任自動失效（需重新審查）
- `RTK_TRUST_PROJECT_FILTERS=1` 環境變數覆蓋僅在 CI 環境中有效（需偵測 CI、GITHUB_ACTIONS、GITLAB_CI、JENKINS_URL、BUILDKITE 之一）
- 非 CI 環境中設定此變數應在 stderr 輸出警告並忽略

### BR-14：rtk trust 指令

- 應讀取並顯示 `.rtk/filters.toml` 全部內容
- 應顯示風險摘要：過濾器數量、是否含 `replace` 規則、`match_output` 規則、萬用模式 `"."`
- 讀取與 hash 計算應使用同一次檔案讀取（防止 TOCTOU）
- 信任後以截斷 hash（前 16 字元）確認
- `--list` 模式列出所有已信任專案及其 hash 與信任日期

### BR-15：rtk untrust 指令

- 應撤銷當前目錄 `.rtk/filters.toml` 的信任
- 檔案已刪除時應優雅處理
- 無信任記錄時顯示「No trust entry found for current directory.」

### BR-16：多代理支援

- 應偵測已安裝的代理整合：OpenCode（plugin 路徑）、Cursor（hooks 目錄）、Codex（AGENTS.md）、Gemini CLI（hooks 目錄）
- 各代理有獨立的 hook 腳本與感知文件格式

## 跨域依賴

| 依賴模組 | 用途 |
|----------|------|
| `core::config::Config` | 載入 `hooks.exclude_commands` 排除清單 |
| `discover::registry` | `rewrite_command()` — 指令改寫的單一事實來源 |
| `hooks::permissions` | `check_command()` — deny/ask/allow 權限判定 |
| `hooks::integrity` | SHA-256 hash 計算與儲存 |
| `hooks::trust` | 專案過濾器信任管理 |
| `hooks::constants` | 路徑常數（CLAUDE_DIR、HOOKS_SUBDIR、REWRITE_HOOK_FILE 等） |
| `core::constants` | RTK_DATA_DIR、TRUSTED_FILTERS_JSON |

## 關鍵程式碼路徑

| 路徑 | 職責 |
|------|------|
| `src/hooks/init.rs` | `rtk init` 入口，多代理安裝邏輯、settings.json 修補、感知文件寫入 |
| `src/hooks/rewrite_cmd.rs` | `rtk rewrite` 入口，exit code 協議（0/1/2/3） |
| `src/hooks/hook_cmd.rs` | Copilot（VS Code + CLI）與 Gemini hook 即時處理 |
| `src/hooks/hook_check.rs` | hook 狀態偵測、版本解析、每日限流警告 |
| `src/hooks/verify_cmd.rs` | `rtk verify` 入口，TOML 過濾器內聯測試執行 |
| `src/hooks/integrity.rs` | SHA-256 計算、hash 儲存/讀取/驗證、執行時閘道 |
| `src/hooks/trust.rs` | 信任儲存 CRUD、`rtk trust`/`rtk untrust` CLI、風險分析 |
