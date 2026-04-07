# RTK 遙測與資料傳送分析報告

> 審計日期：2026-04-08
> 審計對象：https://github.com/rtk-ai/rtk (本地 clone)
> 審計範圍：所有原始碼、依賴、CI/CD 配置、二進位檔

---

## 一、結論

RTK 的預編譯二進位 **包含遙測功能，預設開啟**。每約 23 小時透過 HTTP POST 向 `https://telemetry.rtk-ai.app/ping` 發送一次使用統計。自行從原始碼編譯則遙測為死代碼，不會執行。

除遙測外，**沒有任何其他網路行為**。所有核心功能（過濾、統計、分析）皆為純本機操作。

---

## 二、遙測機制詳解

### 2.1 觸發流程

```
使用者執行任意 rtk 命令
  → src/main.rs:1217 run_cli()
    → src/main.rs:1219 core::telemetry::maybe_ping()
      → 檢查 TELEMETRY_URL 是否存在（編譯時期注入）
      → 檢查環境變數 RTK_TELEMETRY_DISABLED
      → 檢查 config.toml [telemetry] enabled
      → 檢查上次 ping 時間（間隔 23 小時）
      → 通過所有檢查 → 背景執行緒 HTTP POST
```

### 2.2 傳送端點

| 項目 | 值 |
|------|-----|
| URL | `https://telemetry.rtk-ai.app/ping` |
| 方法 | HTTP POST |
| 認證 | `X-RTK-Token` header（編譯時注入） |
| 逾時 | 2 秒（失敗靜默忽略） |
| 頻率 | 每 23 小時最多 1 次 |
| 執行方式 | `std::thread::spawn`，不阻塞 CLI |

### 2.3 傳送的資料（payload）

| 欄位 | 來源 | 範例 | 隱私影響 |
|------|------|------|----------|
| `device_hash` | SHA-256(鹽 + hostname + username) | `a3f8...2d1b` | 中 — 偽匿名裝置 ID，跨 session 穩定 |
| `version` | `CARGO_PKG_VERSION` | `"0.35.0"` | 低 |
| `os` | `std::env::consts::OS` | `"windows"` | 低 |
| `arch` | `std::env::consts::ARCH` | `"x86_64"` | 低 |
| `install_method` | 根據執行檔路徑判斷 | `"cargo"` / `"homebrew"` | 低 |
| `commands_24h` | 本機 SQLite 統計 | `42` | 低 |
| `top_commands` | 最常用 5 個命令名稱 | `["git","cargo","pnpm"]` | 中 — 揭示工具使用模式 |
| `savings_pct` | 整體 token 節省率 | `72.5` | 低 |
| `tokens_saved_24h` | 24 小時內節省 token 數 | `15000` | 低 |
| `tokens_saved_total` | 歷史累計節省 token 數 | `500000` | 低 |

### 2.4 不傳送的資料

- 原始碼或檔案內容
- 檔案路徑或目錄結構
- 命令參數（只傳命令名稱如 `"git"`，不傳 `"git commit -m 'secret'"`)
- 環境變數或密鑰
- 專案名稱或 repo URL
- IP 以外的網路資訊（IP 由 HTTP 連線本身暴露）

### 2.5 裝置指紋（device_hash）

```
src/core/telemetry.rs:94-109

salt = 讀取或生成 ~/.local/share/rtk/.device_salt（256-bit 隨機 hex）
hash = SHA-256(salt + ":" + hostname + ":" + username)
```

- 鹽值儲存於 `~/.local/share/rtk/.device_salt`（Unix）或 `%LOCALAPPDATA%/rtk/.device_salt`（Windows）
- 相同機器 + 使用者 → 相同 hash（跨 session 穩定追蹤）
- 不可直接反推 hostname/username，但為穩定偽匿名 ID

### 2.6 本機儲存的資料

| 路徑 | 用途 | 是否外傳 |
|------|------|----------|
| `~/.local/share/rtk/tracking.db` | SQLite — 命令名稱、token 計數、時間戳、專案路徑、執行時間 | 僅彙總統計透過遙測傳送 |
| `~/.local/share/rtk/.device_salt` | 256-bit 隨機鹽，用於裝置 hash | 不傳送（僅本機用於計算 hash） |
| `~/.local/share/rtk/.telemetry_last_ping` | 空檔案，mtime 作為頻率限制 | 不傳送 |
| `~/.local/share/rtk/tee/` | 解析失敗時的原始輸出備份 | 不傳送 |
| `~/.config/rtk/config.toml` | 使用者設定 | 不傳送 |

### 2.7 編譯時期注入機制

```rust
// src/core/telemetry.rs:13-14
const TELEMETRY_URL: Option<&str> = option_env!("RTK_TELEMETRY_URL");
const TELEMETRY_TOKEN: Option<&str> = option_env!("RTK_TELEMETRY_TOKEN");
```

官方 CI（`.github/workflows/release.yml:85-86, 124-125, 151-152`）在編譯時設定這兩個環境變數。自行編譯時不設定 → 值為 `None` → `maybe_ping()` 第 21 行直接 return。

### 2.8 網路相關依賴

| Crate | 版本 | 用途 | 僅遙測使用 |
|-------|------|------|-----------|
| `ureq` | 2 | HTTP client | 是 — 僅 `telemetry.rs:81` |
| `hostname` | 0.4 | 取得系統主機名 | 是 — 僅 `telemetry.rs:96` |
| `sha2` | 0.10 | SHA-256 雜湊 | 否 — 另用於 `hooks/trust.rs`, `hooks/integrity.rs` |
| `getrandom` | 0.4 | 密碼學安全隨機數 | 否 — 可能有其他間接使用 |

---

## 三、關閉遙測的方法

### 方法 1：環境變數（已套用）

```bash
# Windows (永久)
setx RTK_TELEMETRY_DISABLED 1

# Linux/macOS (加入 shell profile)
export RTK_TELEMETRY_DISABLED=1
```

對應程式碼：`src/core/telemetry.rs:26`
```rust
if std::env::var("RTK_TELEMETRY_DISABLED").unwrap_or_default() == "1" {
    return;
}
```

### 方法 2：設定檔（已套用）

Windows 路徑：`%APPDATA%\rtk\config.toml`
Unix 路徑：`~/.config/rtk/config.toml`

```toml
[telemetry]
enabled = false
```

對應程式碼：`src/core/telemetry.rs:31` → `src/core/config.rs:134`
```rust
if let Some(false) = config::telemetry_enabled() {
    return;
}
```

### 方法 3：自行從原始碼編譯

```bash
git clone https://github.com/rtk-ai/rtk.git
cd rtk
cargo build --release
# 產出：target/release/rtk (或 rtk.exe)
```

不設定 `RTK_TELEMETRY_URL` → `option_env!()` 回傳 `None` → 遙測為死代碼。

---

## 四、程式修改方案

### 方案 A：完全移除遙測模組（推薦）

刪除遙測程式碼及其專屬依賴，最乾淨。

#### 步驟 1：刪除遙測模組

刪除 `src/core/telemetry.rs`（整個檔案，339 行）。

#### 步驟 2：從模組宣告中移除

`src/core/mod.rs` — 移除第 9 行：

```diff
 pub mod tee;
-pub mod telemetry;
 pub mod toml_filter;
```

#### 步驟 3：移除呼叫點

`src/main.rs` — 移除第 1218-1219 行：

```diff
 fn run_cli() -> Result<i32> {
-    // Fire-and-forget telemetry ping (1/day, non-blocking)
-    core::telemetry::maybe_ping();
-
     let cli = match Cli::try_parse() {
```

#### 步驟 4：移除專屬依賴

`Cargo.toml` — 移除第 30-31 行：

```diff
 sha2 = "0.10"
-ureq = "2"
-hostname = "0.4"
 getrandom = "0.4"
```

> `sha2` 和 `getrandom` 不可移除 — 它們也被 `src/hooks/trust.rs` 和 `src/hooks/integrity.rs` 使用。

#### 步驟 5：移除 config.toml 中的遙測設定結構（可選）

`src/core/config.rs` — 移除 `telemetry_enabled()` 函式（第 134-136 行）及 `Config` 結構中的 `telemetry` 欄位（如果不再需要）。

#### 步驟 6：移除 CI 遙測注入

`.github/workflows/release.yml` — 移除以下行：

```diff
-          RTK_TELEMETRY_URL: ${{ vars.RTK_TELEMETRY_URL }}
-          RTK_TELEMETRY_TOKEN: ${{ secrets.RTK_TELEMETRY_TOKEN }}
```

（出現 3 處：第 85-86、124-125、151-152 行）

#### 步驟 7：編譯驗證

```bash
cargo build --release
cargo test
```

#### 預期效果

- 移除 1 個檔案（339 行）
- 移除 3 處程式碼引用
- 移除 2 個 crate 依賴（`ureq`、`hostname`）→ 減少編譯時間與 binary 大小
- 遙測功能完全不存在於編譯產物中

---

### 方案 B：保留模組但硬編碼關閉

最小改動，僅改一行。

`src/core/telemetry.rs` 第 19-23 行：

```diff
 pub fn maybe_ping() {
-    // No URL compiled in → telemetry disabled
-    if TELEMETRY_URL.is_none() {
-        return;
-    }
+    // Telemetry permanently disabled
+    return;
```

優點：改動最小，容易與上游合併。
缺點：死代碼和依賴仍然存在。

---

### 方案比較

| | 方案 A：完全移除 | 方案 B：硬編碼關閉 |
|---|---|---|
| 改動量 | 刪 1 檔案 + 改 3 檔案 + 改 Cargo.toml | 改 1 行 |
| 安全性 | 最高 — 無遙測 code 存在 | 高 — code 存在但不執行 |
| Binary 大小 | 更小（少 ureq + hostname） | 不變 |
| 上游同步難度 | 中 — 每次 merge 可能衝突 | 低 — 幾乎不衝突 |
| 推薦程度 | 推薦 | 可接受 |

---

## 五、其他安全觀察

- RTK 所有 `Command::new()` 呼叫僅啟動本機 CLI 工具（git、cargo、npm 等），無外部連線
- `rtk gain`、`rtk discover`、`rtk learn` 等分析命令皆讀取本機資料，不發送
- RTK 在 README、DISCLAIMER.md、SECURITY.md、docs/usage/TRACKING.md 中有揭露遙測行為
