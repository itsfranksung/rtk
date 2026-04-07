## 1. 移除遙測核心程式碼

- [x] 1.1 確保 no telemetry module in binary：刪除 `src/core/telemetry.rs` 整個檔案
- [x] 1.2 從 `src/core/mod.rs` 移除 `pub mod telemetry;` 宣告
- [x] 1.3 從 `src/main.rs` 移除 `core::telemetry::maybe_ping()` 呼叫及其註解

## 2. 清理設定與追蹤

- [x] [P] 2.1 移除 no telemetry configuration：從 `src/core/config.rs` 刪除 `TelemetryConfig` struct、`Config.telemetry` 欄位、`telemetry_enabled()` 函式
- [x] [P] 2.2 移除 no telemetry-only tracking methods：從 `src/core/tracking.rs` 刪除 `count_commands_since()` 和 `tokens_saved_24h()` 方法
- [x] [P] 2.3 更新 `src/core/tracking.rs` 中 `top_commands()`、`overall_savings_pct()`、`total_tokens_saved()` 的 doc comment，移除 "for telemetry" 字樣

## 3. 移除網路依賴與 CI

- [x] [P] 3.1 確保 no HTTP client dependency：從 `Cargo.toml` 移除 `ureq` 和 `hostname` 依賴
- [x] [P] 3.2 確保 no telemetry in CI/CD pipeline：從 `.github/workflows/release.yml` 移除 3 處 `RTK_TELEMETRY_URL` / `RTK_TELEMETRY_TOKEN` 環境變數

## 4. 更新文件

- [x] [P] 4.1 確保 documentation reflects no-telemetry state：替換 `README.md` 的 `## Privacy & Telemetry` 段落為無遙測聲明
- [x] [P] 4.2 從 `SECURITY.md` 移除 "telemetry abuse" 和 "privacy/telemetry concerns" 條目
- [x] [P] 4.3 從 `docs/contributing/ARCHITECTURE.md`、`docs/contributing/TECHNICAL.md` 移除遙測描述
- [x] [P] 4.4 從 `docs/usage/FEATURES.md`、`docs/usage/TRACKING.md` 移除遙測配置說明
- [x] [P] 4.5 從 `src/core/README.md` 和 `.claude/rules/search-strategy.md` 移除遙測提及

## 5. 驗證

- [x] 5.1 確保 build succeeds after removal：執行 `cargo fmt --all && cargo clippy --all-targets && cargo test --all`
- [x] 5.2 建置 release binary 並用 `strings` 確認不含 `telemetry.rtk-ai.app`、`ureq`、`X-RTK-Token` 字串
