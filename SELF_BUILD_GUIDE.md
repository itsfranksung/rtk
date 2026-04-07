# RTK 自行編譯與安裝指南

從原始碼編譯 RTK 並安裝到你的電腦上。適用於 Windows、macOS、Linux。

---

## 前提：安裝 Rust

所有平台都需要先裝 Rust toolchain。

**Windows：**
到 https://rustup.rs 下載 `rustup-init.exe` 並執行。
安裝時選擇預設選項。安裝完重開終端。

**macOS / Linux：**
```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
source ~/.cargo/env
```

驗證：
```bash
rustc --version
cargo --version
```

---

## 步驟 1：取得原始碼

```bash
git clone https://bitbucket.org/<你的workspace>/rtk.git
cd rtk
```

---

## 步驟 2：編譯

```bash
cargo build --release
```

編譯時間約 2-5 分鐘（首次），產出位置：

| 平台 | 產出路徑 |
|------|---------|
| Windows | `target\release\rtk.exe` |
| macOS | `target/release/rtk` |
| Linux | `target/release/rtk` |

---

## 步驟 3：安裝到 PATH

### Windows

方法 A — 複製到已有的 PATH 目錄：
```powershell
copy target\release\rtk.exe %USERPROFILE%\.cargo\bin\
```

方法 B — 或者用 cargo 直接裝：
```bash
cargo install --path .
```

### macOS / Linux

方法 A — 複製到系統目錄：
```bash
sudo cp target/release/rtk /usr/local/bin/
```

方法 B — 或者用 cargo 直接裝：
```bash
cargo install --path .
```

> `cargo install --path .` 等同於編譯 + 複製到 `~/.cargo/bin/`，一步完成。

---

## 步驟 4：驗證

```bash
rtk --version
rtk gain
```

`rtk gain` 能正常顯示就代表安裝成功。

---

## 步驟 5：設定 AI 工具整合

依照你使用的 AI 工具選一個：

```bash
rtk init -g                     # Claude Code（推薦）
rtk init -g --copilot           # GitHub Copilot
rtk init -g --agent cursor      # Cursor
rtk init -g --gemini            # Gemini CLI
rtk init -g --codex             # Codex
rtk init --agent windsurf       # Windsurf
rtk init --agent cline          # Cline / Roo Code
```

重啟 AI 工具後生效。

---

## 使用教學

安裝完成後，有兩種使用方式：**自動模式**（透過 hook 攔截）和**手動模式**（自己加 `rtk` 前綴）。

### 自動模式（推薦）

執行 `rtk init -g` 後，AI 工具發出的 shell 命令會被自動改寫：

```
AI 下達 git status  →  hook 攔截  →  實際執行 rtk git status  →  精簡輸出回傳給 AI
```

你不需要做任何事，AI 工具自動享有 token 節省。

### 手動模式

在任何命令前面加上 `rtk`：

```bash
rtk git status          # 取代 git status
rtk ls .                # 取代 ls
rtk cargo test          # 取代 cargo test
```

> 即使在命令鏈中，也要每個命令都加 `rtk`：
> ```bash
> rtk git add . && rtk git commit -m "msg" && rtk git push
> ```

---

### 檔案操作

```bash
rtk ls .                        # 精簡目錄樹（隱藏 node_modules/.git 等噪音目錄）
rtk read file.rs                # 讀取檔案
rtk read file.rs -l minimal     # 移除註解和空行
rtk read file.rs -l aggressive  # 僅保留函式簽名（去除函式體）
rtk smart file.rs               # 2 行程式碼摘要（語言/結構/依賴）
rtk find "*.rs" .               # 搜尋檔案，按目錄分組
rtk grep "pattern" .            # 搜尋內容，按檔案分組
rtk diff file1 file2            # 精簡 diff
```

### Git

```bash
rtk git status                  # 精簡狀態
rtk git log -n 10               # 單行 commit 紀錄
rtk git diff                    # 精簡 diff
rtk git add .                   # → "ok"
rtk git commit -m "msg"         # → "ok abc1234"
rtk git push                    # → "ok main"
rtk git pull                    # → "ok 3 files +10 -2"
```

### GitHub CLI

```bash
rtk gh pr list                  # 精簡 PR 列表
rtk gh pr view 42               # PR 詳情
rtk gh issue list               # 精簡 issue 列表
rtk gh run list                 # CI 執行狀態
```

### 測試

```bash
rtk cargo test                  # Rust 測試 — 僅顯示失敗（-90%）
rtk test cargo test             # 同上（通用 wrapper）
rtk pytest                      # Python 測試（-90%）
rtk vitest run                  # Vitest 測試（-99.5%）
rtk playwright test             # E2E 測試（-94%）
rtk go test                     # Go 測試（-90%）
rtk rake test                   # Ruby minitest（-90%）
rtk rspec                       # RSpec（-60%+）
rtk err npm run build           # 任意命令 — 僅顯示錯誤/警告
```

### 建置與 Lint

```bash
rtk cargo build                 # Rust 建置（-80%）
rtk cargo clippy                # Rust clippy（-80%）
rtk tsc                         # TypeScript 錯誤，按檔案分組
rtk lint                        # ESLint/Biome，按規則分組
rtk next build                  # Next.js 建置（-87%）
rtk prettier --check .          # 僅列出需格式化的檔案
rtk ruff check                  # Python lint（-80%）
rtk golangci-lint run           # Go lint（-85%）
```

### 套件管理

```bash
rtk pnpm list                   # 精簡依賴樹
rtk pnpm install                # 安裝（去除噪音）
rtk pip list                    # Python 套件
rtk pip outdated                # 過期套件
rtk bundle install              # Ruby gems
rtk prisma generate             # Prisma（去除 ASCII 圖案）
```

### 容器

```bash
rtk docker ps                   # 精簡容器列表
rtk docker images               # 精簡映像列表
rtk docker logs <container>     # 去重日誌
rtk kubectl pods                # 精簡 pod 列表
rtk kubectl logs <pod>          # 去重日誌
```

### AWS

```bash
rtk aws sts get-caller-identity # 單行身分
rtk aws ec2 describe-instances  # 精簡 instance
rtk aws lambda list-functions   # 名稱/runtime/記憶體
rtk aws logs get-log-events     # 僅時間戳 + 訊息
```

### 資料與分析工具

```bash
rtk json config.json            # JSON 結構（不含值）
rtk deps                        # 依賴摘要
rtk env -f AWS                  # 過濾環境變數
rtk log app.log                 # 去重日誌（重複行摺疊 + 計數）
rtk curl <url>                  # 自動偵測 JSON + schema
rtk summary <any command>       # 任意命令的啟發式摘要
rtk proxy <command>             # 原始穿透（不過濾，但追蹤 token）
```

### 全域旗標

```bash
rtk -u <command>                # Ultra-compact 模式（額外壓縮）
rtk -v <command>                # 顯示詳細資訊（-v, -vv, -vvv）
```

---

### 查看 Token 節省統計

```bash
rtk gain                        # 總覽：節省了多少 token
rtk gain --graph                # ASCII 圖表（最近 30 天趨勢）
rtk gain --history              # 最近命令歷史與各自節省量
rtk gain --daily                # 每日明細
rtk gain --all --format json    # JSON 匯出

rtk discover                    # 找出你錯過的節省機會（分析 AI 工具 session）
rtk session                     # 查看最近 session 的 RTK 採用率
```

---

### 不認識的命令怎麼辦？

RTK 有專屬過濾器的命令會智慧壓縮。沒有專屬過濾器的命令會**原樣穿透**（passthrough），不影響功能，只是不壓縮。所以 `rtk` 前綴永遠安全，不會搞壞任何命令。

---

## 更新

當原始碼有更新時：

```bash
cd rtk
git pull
cargo install --path . --force
```

---

## 解除安裝

```bash
# 移除 AI 工具整合
rtk init -g --uninstall

# 移除 binary
cargo uninstall rtk
```

---

## 常見問題

### `cargo build` 失敗

```bash
rustup update stable
cargo clean
cargo build --release
```

### `rtk` 指令找不到

確認 `~/.cargo/bin` 在你的 PATH 中：

```bash
# Linux/macOS — 加到 ~/.bashrc 或 ~/.zshrc
export PATH="$HOME/.cargo/bin:$PATH"

# Windows — 通常 rustup 安裝時已自動加入
# 若沒有，手動加入 %USERPROFILE%\.cargo\bin 到系統 PATH
```

### Windows 上需要 Visual Studio Build Tools

Rust 在 Windows 上預設使用 MSVC。如果沒有，rustup 安裝時會提示你裝 [Visual Studio Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/)，選「Desktop development with C++」即可。
