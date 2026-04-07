# Git 過濾器（git-filters）

## 概述

此能力域涵蓋 RTK 對 Git、GitHub CLI（gh）、Graphite CLI（gt）及獨立 diff 指令的輸出壓縮過濾。目標為減少 60-90% 的 token 消耗，同時保留 LLM 決策所需的關鍵資訊。

涵蓋的頂層指令：
- `rtk git <subcommand>` — 12 個子指令 + 未知子指令透傳
- `rtk gh <subcommand>` — 5 個子指令群（pr, issue, run, repo, api）
- `rtk gt <subcommand>` — 6 個子指令（log, submit, sync, restack, create, branch）+ 未知子指令透傳
- `rtk diff <file1> <file2>` — 獨立檔案比對

---

## 業務規則

### 規則：全域參數傳遞

Git 指令應支援全域參數（`-C`, `-c`, `--git-dir`, `--work-tree`, `--no-pager`, `--no-optional-locks`, `--bare`, `--literal-pathspecs`），這些參數應在子指令參數之前傳遞給底層 git 指令。

#### 場景：使用 -C 切換目錄
- 當使用者執行 `rtk git -C /path status`
- 則全域參數 `-C /path` 應置於 `status` 之前傳遞給 git

---

### 規則：未知子指令透傳

#### 場景：git 未知子指令
- 當使用者執行 `rtk git <unknown-subcmd> [args]`
- 則應以 `run_passthrough` 直接執行原始指令，不進行過濾
- 且應追蹤指令用量（passthrough 模式，0% savings）

#### 場景：gh 未知子指令
- 當使用者執行 `rtk gh <unknown-subcmd> [args]`
- 則應透傳至 gh CLI

#### 場景：gt 未知子指令
- 當 gt 子指令非 log/submit/sync/restack/create/branch
- 且子指令為已知 git 指令（status, diff, show, add, push, pull, fetch, stash, worktree）
- 則應路由至 RTK 的 git 過濾器
- 否則應透傳至 gt CLI

---

### 規則：失敗回退與結束碼傳播

所有過濾器應遵循 RTK 的 fallback 模式：

#### 場景：底層指令失敗
- 當底層 git/gh/gt 指令回傳非零結束碼
- 則應將 stderr 輸出至 stderr
- 且應傳播原始結束碼（`std::process::exit(code)`）

#### 場景：verbose 模式
- 當 verbose > 0
- 則應在 stderr 輸出除錯資訊（如「Running: gt log ...」）

---

### 規則：Token 追蹤

所有過濾器應透過 `tracking::TimedExecution` 追蹤原始輸出與壓縮輸出，記錄至 SQLite 資料庫，用於 `rtk gain` 統計。

---

## Git 子指令過濾規則

### 規則：git status 過濾

#### 場景：無參數（預設模式）
- 當執行 `rtk git status`（無額外參數）
- 則應使用 `--porcelain -b` 取得結構化輸出
- 且應解析為精簡格式：
  - 第一行：`* <branch>...tracking-info`
  - 已暫存：`+ Staged: N files`（列出檔案，上限由 `config::limits().status_max_files` 控制）
  - 已修改：`~ Modified: N files`
  - 未追蹤：`? Untracked: N files`（上限由 `status_max_untracked` 控制）
  - 衝突：`conflicts: N files`
  - 若無任何變更：`clean — nothing to commit`
- 且超過上限的檔案應顯示 `... +N more`

#### 場景：有參數
- 當使用者提供額外參數（如 `--short`, `--porcelain`）
- 則應以最小過濾模式執行：
  - 移除 git 提示行（`(use "git add...` 等）
  - 移除空行
  - 保留其餘輸出

#### 場景：非 git 倉庫
- 當 stderr 包含 "not a git repository"
- 則應輸出 "Not a git repository" 並回傳非零結束碼

---

### 規則：git log 過濾

#### 場景：無格式參數（預設模式）
- 當使用者未指定 `--oneline`、`--pretty`、`--format`
- 則應注入格式：`--pretty=format:%h %s (%ar) <%an>%n%b%n---END---`
- 且預設限制為 10 筆提交（`-10`）
- 且預設加入 `--no-merges`（除非使用者指定 `--merges` 或 `--min-parents=2`）

#### 場景：使用者指定格式
- 當使用者提供 `--oneline`、`--pretty`、`--format`
- 則不注入 RTK 格式
- 且若未指定數量限制，預設為 `-50`

#### 場景：使用者指定數量限制
- 當使用者提供 `-N`、`-n N`、`--max-count=N`、`--max-count N`
- 則應尊重使用者的限制
- 且不應進行行數截斷
- 且截斷寬度應為 120 字元（而非預設的 80 字元）

#### 場景：提交主體處理
- 當使用 RTK 注入格式時
- 則應以 `---END---` 分割提交區塊
- 且每個提交保留最多 3 行非空、非 trailer（`Signed-off-by:`, `Co-authored-by:`）的主體行
- 且超過 3 行的主體應顯示 `[+N lines omitted]`
- 且主體行以 2 格縮排顯示

---

### 規則：git diff 過濾

#### 場景：預設模式（compact diff）
- 當執行 `rtk git diff`（無 `--stat`、`--no-compact` 參數）
- 則應先執行 `git diff --stat` 並輸出統計摘要
- 再執行 `git diff` 並以 `compact_diff` 壓縮：
  - 每個檔案顯示檔名
  - 保留 hunk header（`@@ ... @@`）含函式名稱
  - 每個 hunk 最多顯示 100 行變更
  - 超過上限的行顯示 `... (N lines truncated)`
  - 全域最多 500 行（可由 `max_lines` 參數覆寫）
  - 結尾顯示每個檔案的 `+N -M` 統計
  - 若有截斷則顯示 `[full diff: rtk git diff --no-compact]` 提示

#### 場景：stat 模式
- 當使用者提供 `--stat`、`--numstat`、`--shortstat`
- 則應直接透傳 git 輸出

#### 場景：no-compact 模式
- 當使用者提供 `--no-compact`
- 則應移除此 RTK 專屬旗標，直接透傳 git diff 輸出

---

### 規則：git show 過濾

#### 場景：預設模式
- 當執行 `rtk git show`（無 stat/format/blob 參數）
- 則應分三步執行：
  1. 一行提交摘要：`%h %s (%ar) <%an>`
  2. `--stat` 統計
  3. `compact_diff` 壓縮的差異
- 且預設最多 500 行

#### 場景：blob 模式
- 當參數包含 `rev:path` 格式（如 `HEAD:src/main.rs`）
- 則應直接透傳，不進行壓縮
- 且使用 `print!` 而非 `println!` 避免多餘換行

#### 場景：stat/format 模式
- 當使用者提供 `--stat`、`--pretty`、`--format`
- 則應直接透傳

---

### 規則：git add 過濾

#### 場景：成功
- 當 `git add` 成功
- 則應執行 `git diff --cached --stat --shortstat` 取得摘要
- 且輸出格式為 `ok <shortstat>`（如 `ok 3 files changed, 10 insertions(+)`）
- 若無內容可加：`ok (nothing to add)`

#### 場景：無參數
- 當未提供參數
- 則預設為 `git add .`

---

### 規則：git commit 過濾

#### 場景：成功
- 當 `git commit` 成功
- 則應從輸出首行提取提交雜湊
- 且輸出 `ok <hash>`（7 位元雜湊）

#### 場景：nothing to commit
- 當 stderr 或 stdout 包含 "nothing to commit"
- 則輸出 `ok (nothing to commit)`
- 且不回傳非零結束碼

#### 場景：stdin 繼承
- 當執行 commit
- 則應繼承 stdin（支援互動式編輯器）

---

### 規則：git push 過濾

#### 場景：成功
- 當 push 成功
- 則應從 stderr 中尋找包含 "->" 的行
- 且輸出 `ok <branch-info>`

#### 場景：已是最新
- 當 stderr 包含 "Everything up-to-date"
- 則輸出 `ok (up-to-date)`

---

### 規則：git pull 過濾

#### 場景：已是最新
- 當 stdout 包含 "Already up to date" 或 "Already up-to-date"
- 則輸出 `ok (up-to-date)`

#### 場景：有更新
- 當 pull 帶回變更
- 則應解析 "N files changed, M insertions(+), K deletions(-)"
- 且輸出 `ok N files +M -K`

---

### 規則：git branch 過濾

#### 場景：列表模式（預設）
- 當無參數或僅有列表旗標（`-a`, `-r`, `--all` 等）
- 則應顯示精簡分支清單：
  - `* <current-branch>` — 目前分支
  - `  <local-branch>` — 本地分支
  - `  remote-only (N):` — 僅存在於遠端的分支（最多 10 個）
  - 超過 10 個遠端分支顯示 `... +N more`
- 且應過濾 `remotes/origin/HEAD` 指標
- 且應過濾已有本地對應的遠端分支

#### 場景：--show-current
- 當使用 `--show-current`
- 則應直接輸出分支名稱（不加 "ok" 前綴）

#### 場景：寫入操作
- 當使用 `-d`, `-D`, `-m`, `-M`, `-c`, `-C`, `--set-upstream-to`, `-u`, `--unset-upstream`, `--edit-description`
- 或有非旗標的位置參數且無列表旗標（表示建立分支）
- 則成功時輸出 `ok`

---

### 規則：git fetch 過濾

#### 場景：成功
- 當 fetch 成功
- 則應計算 stderr 中包含 "->" 或 "[new" 的行數
- 且有新 ref 時輸出 `ok fetched (N new refs)`
- 否則輸出 `ok fetched`

---

### 規則：git stash 過濾

#### 場景：stash list
- 當執行 `stash list`
- 且無 stash 時輸出 "No stashes"
- 否則應精簡格式：從 `stash@{N}: WIP on branch: hash message` 移除中間的 "WIP on branch:" 前綴

#### 場景：stash show
- 當執行 `stash show`
- 則自動加入 `-p` 旗標
- 且以 `compact_diff` 壓縮輸出（上限 100 行）

#### 場景：stash 寫入操作（pop, apply, drop, push）
- 當執行 pop/apply/drop/push
- 則成功時輸出 `ok stash <subcmd>`

#### 場景：stash 預設（無子指令）
- 當執行 `rtk git stash`（無子指令）
- 且無本地變更時：`ok (nothing to stash)`
- 否則：`ok stashed`

#### 場景：stash 未知子指令
- 則透傳至 git，成功時輸出 `ok stash <subcmd>`

---

### 規則：git worktree 過濾

#### 場景：列表模式（預設）
- 當無 add/remove/prune/lock/unlock/move 參數
- 則自動執行 `git worktree list`
- 且將 home 目錄路徑替換為 `~`
- 且保留 hash 和分支資訊

#### 場景：寫入操作
- 當參數包含 add/remove/prune/lock/unlock/move
- 則成功時輸出 `ok`

---

## GitHub CLI（gh）過濾規則

### 規則：--json 旗標透傳

#### 場景：使用者指定 --json
- 當 args 中包含 `--json`
- 則應完全透傳至 gh CLI，不進行 RTK 過濾

---

### 規則：gh pr 過濾

#### 場景：pr list
- 則應以 JSON 模式查詢 `number,title,state,author,updatedAt`
- 且顯示最多 20 筆 PR
- 且每筆格式為 `<state-icon> #<number> <title-truncated-60> (<author>)`
- 且 state icon：`[open]`/`[merged]`/`[closed]`（ultra_compact 模式：`O`/`M`/`C`）

#### 場景：pr view
- 則應以 JSON 查詢 `number,title,state,author,body,url,mergeable,reviews,statusCheckRollup`
- 且顯示標題、作者、狀態、合併性（`[ok]`/`[x]`/`?`）
- 且顯示審查統計（approved/changes requested 計數）
- 且顯示 CI checks 統計（passed/total、failed 數量）
- 且顯示 URL
- 且 body 通過 markdown 過濾器處理（移除 HTML 註釋、badge、image-only 行、水平線，保留程式碼區塊）

#### 場景：pr view 透傳
- 當 extra_args 包含 `--json`、`--jq`、`--web`、`--comments`
- 則應透傳

#### 場景：pr checks
- 則應解析輸出中的 `[ok]`/`pass`、`[x]`/`fail`、`*`/`pending` 行
- 且輸出摘要：passed/failed/pending 計數及失敗檢查清單

#### 場景：pr status
- 則應以 JSON 查詢，顯示使用者建立的 PR（最多 5 筆）
- 格式：`#<number> <title-truncated-50> [<reviewDecision>]`

#### 場景：pr create
- 則成功時輸出 `ok created #<number> <url>`

#### 場景：pr merge
- 因為是破壞性操作，應完全透傳

#### 場景：pr diff
- 預設以 `compact_diff` 壓縮（上限 500 行）
- 支援 `--no-compact` 旗標透傳
- 當使用者指定 `--name-only`、`--name-status`、`--stat`、`--numstat`、`--shortstat` 時透傳

#### 場景：pr comment / pr edit
- 則成功時輸出 `ok <action> #<number>`

---

### 規則：gh issue 過濾

#### 場景：issue list
- 則應以 JSON 查詢 `number,title,state,author`
- 且顯示最多 20 筆（格式同 pr list）

#### 場景：issue view
- 則應以 JSON 查詢 `number,title,state,author,body,url`
- 且 body 通過 markdown 過濾器
- 透傳條件同 pr view

---

### 規則：gh run 過濾

#### 場景：run list
- 則應以 JSON 查詢 `databaseId,name,status,conclusion,createdAt`
- 且限制 10 筆
- 格式：`<conclusion-icon> <name-truncated-50> [<id>]`

#### 場景：run view
- 則應解析 JOBS 區段，只顯示失敗的 job
- 且顯示 Status/Conclusion 行
- 透傳條件：`--log-failed`、`--log`、`--json`

---

### 規則：gh repo view

- 則應以 JSON 查詢 `name,owner,description,url,stargazerCount,forkCount,isPrivate`
- 格式：`owner/name` + visibility + description（截斷 80 字元）+ stars/forks + URL

---

### 規則：gh api 透傳

- 因為 api 是進階指令，應完全透傳
- 記錄 0% savings 指標

---

## Graphite CLI（gt）過濾規則

### 規則：gt log 過濾

#### 場景：預設或 long 模式
- 則應以 `filter_gt_log_entries` 過濾：
  - 移除 email 地址
  - 截斷每行至 120 字元
  - 最多顯示 15 個條目（以圖形節點符號 `◉`, `○`, `◯`, `◆`, `●`, `@`, `*` 辨識）
  - 超過上限顯示 `... +N more entries`

#### 場景：short 模式
- 當 `gt log short`
- 則不進行過濾（identity passthrough）

---

### 規則：gt submit 過濾

- 則應提取 pushed 分支名稱與 PR 建立/更新資訊
- 格式：`pushed <branch1>, <branch2>` + `<action> PR #<num> <branch> [url]`

---

### 規則：gt sync 過濾

- 則應計算 synced 與 deleted 數量
- 格式：`ok sync: N synced, M deleted (<branch-names>)`

---

### 規則：gt restack 過濾

- 則應計算 restacked 分支數
- 格式：`ok restacked N branches`

---

### 規則：gt create 過濾

- 則應提取建立的分支名稱
- 格式：`ok created <branch-name>`

---

### 規則：gt branch

- 不進行過濾（identity passthrough）

---

### 規則：gt 未知子指令路由至 git

#### 場景：已知 git 指令
- 當 gt 子指令為 status/diff/show/add/push/pull/fetch/stash/worktree
- 則應路由至 RTK 的 `git::run()` 使用對應的 `GitCommand` 變體

---

## 獨立 Diff 過濾規則

### 規則：檔案比對模式

#### 場景：兩個檔案
- 當執行 `rtk diff <file1> <file2>`
- 則應逐行比對
- 且相似度 > 0.5（Jaccard 字元集合）的行分類為「修改」
- 且相似度 <= 0.5 的行分類為「移除 + 新增」
- 顯示摘要：`<file1> -> <file2>` + `+N added, -M removed, ~K modified`
- 所有變更行完整顯示，不截斷

#### 場景：相同檔案
- 當兩檔案內容相同
- 則輸出 `[ok] Files are identical`

### 規則：stdin 模式

#### 場景：unified diff 輸入
- 當從 stdin 讀取 unified diff 格式
- 則應以 `condense_unified_diff` 壓縮：
  - 格式：`[file] <path> (+N -M)` + 所有 +/- 行
  - 超過 10 行變更顯示 `... +N more`

---

## 共用元件

### Markdown 過濾器（gh_cmd.rs）

用於 gh pr view 和 gh issue view 的 body 處理：
- 移除 HTML 註釋（`<!-- ... -->`）
- 移除 badge 行（`[![...](...)][...]`）
- 移除僅包含圖片的行（`![...](...)` 獨立一行）
- 移除水平線（`---`, `***`, `___`）
- 壓縮連續空行（3 行以上壓縮為 2 行）
- 保留程式碼區塊（``` 或 ~~~）內容不變

### compact_diff（git.rs）

用於 git diff、git show、gh pr diff、git stash show：
- 提取檔名（從 `diff --git a/... b/...`）
- 保留完整 hunk header（`@@ ... @@` 含後方函式名稱）
- 每個 hunk 最多 100 行（含 context 行）
- 全域上限參數（預設 500 行）
- 截斷提示：`... (N lines truncated)` + `[full diff: rtk git diff --no-compact]`

---

## 跨域依賴

| 方向 | 來源 | 目標 | 關聯欄位/函式 |
|------|------|------|----------------|
| 使用 | git-filters | `core::tracking` | `TimedExecution::start()`, `.track()`, `.track_passthrough()` |
| 使用 | git-filters | `core::utils` | `exit_code_from_output()`, `exit_code_from_status()`, `resolved_command()`, `strip_ansi()`, `truncate()`, `ok_confirmation()` |
| 使用 | git-filters | `core::config` | `config::limits().status_max_files`, `config::limits().status_max_untracked` |
| 使用 | git-filters | `core::runner` | `run_filtered()`, `run_passthrough()`, `RunOptions` |
| 使用 | git-filters | `core::tee` | `tee_and_hint()` — gt 指令的 raw 輸出恢復 |
| 使用 | gh_cmd | git（本模組） | `git::compact_diff()` — 用於 gh pr diff |
| 使用 | gt_cmd | git（本模組） | `git::run()`, `git::GitCommand` — gt 未知子指令路由至 git 過濾器 |
| 使用 | gh_cmd | serde_json | `Value` 類型 — gh JSON 回應解析 |

---

## 關鍵程式碼路徑

| 路徑 | 職責 |
|------|------|
| `src/main.rs` — `Commands::Git`, `GitCommands` enum | 指令路由與 Clap 參數定義 |
| `src/main.rs` — `Commands::Gh` | gh 指令路由入口 |
| `src/cmds/git/git.rs` — `run()` | Git 子指令分派器 |
| `src/cmds/git/git.rs` — `compact_diff()` | 共用 diff 壓縮邏輯 |
| `src/cmds/git/git.rs` — `filter_log_output()` | Log 輸出後處理 |
| `src/cmds/git/git.rs` — `format_status_output()` | Status porcelain 解析 |
| `src/cmds/git/git.rs` — `filter_branch_output()` | Branch 列表壓縮 |
| `src/cmds/git/git.rs` — `filter_stash_list()` | Stash 列表精簡 |
| `src/cmds/git/git.rs` — `filter_worktree_list()` | Worktree 列表 home 路徑替換 |
| `src/cmds/git/git.rs` — `run_passthrough()` | 未知 git 子指令透傳 |
| `src/cmds/git/gh_cmd.rs` — `run()` | gh 子指令分派器 |
| `src/cmds/git/gh_cmd.rs` — `filter_markdown_body()` | Markdown 雜訊過濾 |
| `src/cmds/git/gh_cmd.rs` — `format_pr_view()` | PR 詳情格式化 |
| `src/cmds/git/gh_cmd.rs` — `format_pr_checks()` | CI checks 摘要 |
| `src/cmds/git/gt_cmd.rs` — `run_gt_filtered()` | gt 通用過濾執行器 |
| `src/cmds/git/gt_cmd.rs` — `filter_gt_log_entries()` | gt log 條目壓縮 |
| `src/cmds/git/gt_cmd.rs` — `filter_gt_submit()` | gt submit 摘要 |
| `src/cmds/git/diff_cmd.rs` — `run()` | 獨立檔案比對 |
| `src/cmds/git/diff_cmd.rs` — `condense_unified_diff()` | stdin unified diff 壓縮 |

---

## Lazy Static Regex 清單

| 模組 | 名稱 | 模式 | 用途 |
|------|------|------|------|
| gh_cmd | `HTML_COMMENT_RE` | `(?s)<!--.*?-->` | 移除 HTML 註釋 |
| gh_cmd | `BADGE_LINE_RE` | `^\s*\[!\[...\](...)\]\(...\)\s*$` | 移除 badge 行 |
| gh_cmd | `IMAGE_ONLY_LINE_RE` | `^\s*!\[...\](...)\s*$` | 移除圖片行 |
| gh_cmd | `HORIZONTAL_RULE_RE` | `^\s*(?:---+\|\*\*\*+\|___+)\s*$` | 移除水平線 |
| gh_cmd | `MULTI_BLANK_RE` | `\n{3,}` | 壓縮多餘空行 |
| gt_cmd | `EMAIL_RE` | `\b[A-Za-z0-9._%+-]+@...` | 移除 email 地址 |
| gt_cmd | `BRANCH_NAME_RE` | `(?:Created\|Pushed\|...)branch\s+...` | 提取分支名稱 |
| gt_cmd | `PR_LINE_RE` | `(Created\|Updated)\s+pull\s+request\s+#(\d+)...` | 提取 PR 資訊 |

---

<!-- @trace
src/cmds/git/git.rs
src/cmds/git/gh_cmd.rs
src/cmds/git/gt_cmd.rs
src/cmds/git/diff_cmd.rs
src/cmds/git/mod.rs
src/main.rs (Commands::Git, GitCommands enum, Commands::Gh)
src/core/tracking.rs (TimedExecution)
src/core/utils.rs (exit_code_from_output, resolved_command, strip_ansi, truncate, ok_confirmation)
src/core/config.rs (limits().status_max_files, limits().status_max_untracked)
src/core/runner.rs (run_filtered, run_passthrough, RunOptions)
src/core/tee.rs (tee_and_hint)
-->
