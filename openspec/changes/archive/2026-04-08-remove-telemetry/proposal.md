## Why

RTK 是從上游 rtk-ai/rtk fork 出來的本地工具。上游內建的遙測機制（每 23 小時一次 HTTP ping、裝置指紋雜湊、使用統計回傳）對 fork 而言毫無用處，反而引入不必要的網路依賴（`ureq`、`hostname`）、增加 binary 體積，並在使用者機器上留下指紋檔案。徹底移除可確保 RTK 完全離線運作，不向外傳送任何資料。

## What Changes

1. **刪除 `src/core/telemetry.rs` 整個模組** — HTTP ping、裝置雜湊、salt 生成、marker 檔案管理
2. **移除 `src/main.rs` 中的 `maybe_ping()` 呼叫點**
3. **清理 `src/core/config.rs`** — 移除 `TelemetryConfig` struct、`telemetry` 欄位、`telemetry_enabled()` 函式
4. **清理 `src/core/tracking.rs`** — 刪除僅供遙測使用的 `count_commands_since()` 和 `tokens_saved_24h()` 方法；保留的方法移除 "for telemetry" 註解
5. **移除 `Cargo.toml` 中的 `ureq` 和 `hostname` 依賴**
6. **移除 `.github/workflows/release.yml` 中的 `RTK_TELEMETRY_URL` / `RTK_TELEMETRY_TOKEN` 環境變數注入（3 處）**
7. **更新所有文件** — README、SECURITY、ARCHITECTURE、TECHNICAL、FEATURES、TRACKING、core/README、search-strategy 中的遙測相關段落

## Non-Goals

- **不動 `CHANGELOG.md`** — 遙測相關的歷史條目保留作為記錄
- **不移除 `sha2`、`getrandom`** — 其他模組（hooks/trust、hooks/integrity）仍在使用
- **不修改 `tracking.db` 結構** — 本地追蹤機制（`rtk gain`）保持不變
- **不處理使用者現有 `config.toml` 中的 `[telemetry]` 段落** — serde 會靜默忽略未知欄位，無需額外遷移

## Capabilities

### New Capabilities

- `no-telemetry`: 確保 RTK binary 不包含任何遙測程式碼、網路呼叫能力、或外部資料傳送機制

### Modified Capabilities

（無）

## Impact

- Affected specs: `no-telemetry`（新建）
- Affected code:
  - `src/core/telemetry.rs`（刪除）
  - `src/core/mod.rs`（移除 1 行）
  - `src/main.rs`（移除 2 行）
  - `src/core/config.rs`（移除 ~15 行）
  - `src/core/tracking.rs`（移除 2 方法 + 更新 3 註解）
  - `Cargo.toml`（移除 2 依賴）
  - `.github/workflows/release.yml`（移除 6 行）
  - `README.md`、`SECURITY.md`、`docs/contributing/ARCHITECTURE.md`、`docs/contributing/TECHNICAL.md`、`docs/usage/FEATURES.md`、`docs/usage/TRACKING.md`、`src/core/README.md`、`.claude/rules/search-strategy.md`（文件更新）
