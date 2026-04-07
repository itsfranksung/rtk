# 禁止遙測（No Telemetry）

## 概述

確保 RTK 不包含任何遙測功能、不發送任何網路請求、不依賴 HTTP 客戶端套件。RTK 完全在本機運行，所有使用數據僅存於本地 SQLite 資料庫。此規格定義了遙測移除後的預期狀態，作為持續性約束防止遙測功能回歸。

## 業務規則

### 規則：二進位檔不含遙測模組

RTK 二進位檔不應包含任何遙測模組、遙測函式或遙測相關程式碼路徑。`src/core/telemetry.rs` 檔案不應存在於原始碼樹中。

#### 場景：遙測模組已從原始碼移除

- **當**檢查原始碼樹時
- **則** `src/core/telemetry.rs` 不應存在
- **且** `src/core/mod.rs` 不應包含 `pub mod telemetry`

#### 場景：主程式無遙測呼叫

- **當**檢查 `src/main.rs` 時
- **則**不應包含任何對 `telemetry::maybe_ping` 或 `core::telemetry` 的參照


<!-- @trace
source: remove-telemetry
updated: 2026-04-08
code:
  - SELF_BUILD_GUIDE.md
  - docs/contributing/ARCHITECTURE.md
  - docs/usage/FEATURES.md
  - .spectra.yaml
  - Cargo.toml
  - rustup-init.exe
  - src/core/mod.rs
  - src/core/tracking.rs
  - RTK_TOKEN_SAVINGS_GUIDE.md
  - docs/contributing/TECHNICAL.md
  - .github/workflows/release.yml
  - src/core/telemetry.rs
  - src/main.rs
  - README.md
  - docs/usage/TRACKING.md
  - RTK_TELEMETRY_AUDIT.md
  - src/core/README.md
  - PLAN_JAVA_TEST_SUPPORT.md
  - SECURITY.md
  - CLAUDE.md
  - src/core/config.rs
  - PLAN_REMOVE_TELEMETRY.md
-->

---
### 規則：不依賴 HTTP 客戶端

RTK 二進位檔不應依賴 `ureq` 或 `hostname` 套件。這些套件應從 `Cargo.toml` 中移除。

#### 場景：ureq 已從依賴移除

- **當**檢查 `Cargo.toml` 時
- **則**不應列出 `ureq` 作為依賴

#### 場景：hostname 已從依賴移除

- **當**檢查 `Cargo.toml` 時
- **則**不應列出 `hostname` 作為依賴

#### 場景：二進位檔不含 HTTP 客戶端符號

- **當**建置 release 二進位檔並以 `strings` 檢查時
- **則**不應包含 `telemetry.rtk-ai.app`、`X-RTK-Token` 或 `ureq` 字串


<!-- @trace
source: remove-telemetry
updated: 2026-04-08
code:
  - SELF_BUILD_GUIDE.md
  - docs/contributing/ARCHITECTURE.md
  - docs/usage/FEATURES.md
  - .spectra.yaml
  - Cargo.toml
  - rustup-init.exe
  - src/core/mod.rs
  - src/core/tracking.rs
  - RTK_TOKEN_SAVINGS_GUIDE.md
  - docs/contributing/TECHNICAL.md
  - .github/workflows/release.yml
  - src/core/telemetry.rs
  - src/main.rs
  - README.md
  - docs/usage/TRACKING.md
  - RTK_TELEMETRY_AUDIT.md
  - src/core/README.md
  - PLAN_JAVA_TEST_SUPPORT.md
  - SECURITY.md
  - CLAUDE.md
  - src/core/config.rs
  - PLAN_REMOVE_TELEMETRY.md
-->

---
### 規則：不含遙測設定

`Config` 結構體不應包含 `telemetry` 欄位。`TelemetryConfig` 結構體與 `telemetry_enabled()` 函式不應存在。

#### 場景：TelemetryConfig 結構體已移除

- **當**檢查 `src/core/config.rs` 時
- **則**不應包含 `TelemetryConfig` 結構體定義
- **且**不應包含 `telemetry_enabled()` 函式定義
- **且** `Config` 結構體不應有 `telemetry` 欄位

#### 場景：使用者設定含遙測區段時的相容性

- **當**使用者的 `config.toml` 包含 `[telemetry]` 區段
- **且** RTK 載入該設定時
- **則**設定應成功載入而不報錯（serde 忽略未知欄位）


<!-- @trace
source: remove-telemetry
updated: 2026-04-08
code:
  - SELF_BUILD_GUIDE.md
  - docs/contributing/ARCHITECTURE.md
  - docs/usage/FEATURES.md
  - .spectra.yaml
  - Cargo.toml
  - rustup-init.exe
  - src/core/mod.rs
  - src/core/tracking.rs
  - RTK_TOKEN_SAVINGS_GUIDE.md
  - docs/contributing/TECHNICAL.md
  - .github/workflows/release.yml
  - src/core/telemetry.rs
  - src/main.rs
  - README.md
  - docs/usage/TRACKING.md
  - RTK_TELEMETRY_AUDIT.md
  - src/core/README.md
  - PLAN_JAVA_TEST_SUPPORT.md
  - SECURITY.md
  - CLAUDE.md
  - src/core/config.rs
  - PLAN_REMOVE_TELEMETRY.md
-->

---
### 規則：不含僅供遙測使用的追蹤方法

`Tracker` 結構體不應包含僅供遙測模組使用的方法。其他模組（如 `gain.rs`）使用的方法應予保留。

#### 場景：僅供遙測的方法已移除

- **當**檢查 `src/core/tracking.rs` 時
- **則**不應包含 `count_commands_since()` 方法
- **且**不應包含 `tokens_saved_24h()` 方法

#### 場景：共用方法已保留

- **當**檢查 `src/core/tracking.rs` 時
- **則**應包含 `top_commands()` 方法
- **且**應包含 `overall_savings_pct()` 方法
- **且**應包含 `total_tokens_saved()` 方法
- **且**這些方法的文件註解不應包含 "for telemetry"


<!-- @trace
source: remove-telemetry
updated: 2026-04-08
code:
  - SELF_BUILD_GUIDE.md
  - docs/contributing/ARCHITECTURE.md
  - docs/usage/FEATURES.md
  - .spectra.yaml
  - Cargo.toml
  - rustup-init.exe
  - src/core/mod.rs
  - src/core/tracking.rs
  - RTK_TOKEN_SAVINGS_GUIDE.md
  - docs/contributing/TECHNICAL.md
  - .github/workflows/release.yml
  - src/core/telemetry.rs
  - src/main.rs
  - README.md
  - docs/usage/TRACKING.md
  - RTK_TELEMETRY_AUDIT.md
  - src/core/README.md
  - PLAN_JAVA_TEST_SUPPORT.md
  - SECURITY.md
  - CLAUDE.md
  - src/core/config.rs
  - PLAN_REMOVE_TELEMETRY.md
-->

---
### 規則：CI/CD 流程不含遙測

CI/CD 流程不應在建置時注入遙測相關的環境變數。

#### 場景：Release 工作流程已清理

- **當**檢查 `.github/workflows/release.yml` 時
- **則**不應包含 `RTK_TELEMETRY_URL` 或 `RTK_TELEMETRY_TOKEN` 的參照


<!-- @trace
source: remove-telemetry
updated: 2026-04-08
code:
  - SELF_BUILD_GUIDE.md
  - docs/contributing/ARCHITECTURE.md
  - docs/usage/FEATURES.md
  - .spectra.yaml
  - Cargo.toml
  - rustup-init.exe
  - src/core/mod.rs
  - src/core/tracking.rs
  - RTK_TOKEN_SAVINGS_GUIDE.md
  - docs/contributing/TECHNICAL.md
  - .github/workflows/release.yml
  - src/core/telemetry.rs
  - src/main.rs
  - README.md
  - docs/usage/TRACKING.md
  - RTK_TELEMETRY_AUDIT.md
  - src/core/README.md
  - PLAN_JAVA_TEST_SUPPORT.md
  - SECURITY.md
  - CLAUDE.md
  - src/core/config.rs
  - PLAN_REMOVE_TELEMETRY.md
-->

---
### 規則：文件反映無遙測狀態

所有文件應準確反映 RTK 不執行遙測且不發送任何網路請求。

#### 場景：README 隱私區段已更新

- **當**檢查 `README.md` 時
- **則**應包含隱私區段，說明 RTK 完全在本機運行且無遙測

#### 場景：文件中無遙測描述

- **當**檢查文件檔案（SECURITY.md、ARCHITECTURE.md、TECHNICAL.md、FEATURES.md、TRACKING.md、src/core/README.md）時
- **則**不應將遙測描述為現行功能或設定選項


<!-- @trace
source: remove-telemetry
updated: 2026-04-08
code:
  - SELF_BUILD_GUIDE.md
  - docs/contributing/ARCHITECTURE.md
  - docs/usage/FEATURES.md
  - .spectra.yaml
  - Cargo.toml
  - rustup-init.exe
  - src/core/mod.rs
  - src/core/tracking.rs
  - RTK_TOKEN_SAVINGS_GUIDE.md
  - docs/contributing/TECHNICAL.md
  - .github/workflows/release.yml
  - src/core/telemetry.rs
  - src/main.rs
  - README.md
  - docs/usage/TRACKING.md
  - RTK_TELEMETRY_AUDIT.md
  - src/core/README.md
  - PLAN_JAVA_TEST_SUPPORT.md
  - SECURITY.md
  - CLAUDE.md
  - src/core/config.rs
  - PLAN_REMOVE_TELEMETRY.md
-->

---
### 規則：移除後建置成功

遙測移除後，專案應能成功編譯且所有測試應通過。

#### 場景：乾淨建置

- **當**執行 `cargo build --release` 時
- **則**應成功完成，無任何錯誤

#### 場景：所有測試通過

- **當**執行 `cargo test --all` 時
- **則**所有測試應通過（遙測測試已隨模組一併移除）

<!-- @trace
source: remove-telemetry
updated: 2026-04-08
code:
  - SELF_BUILD_GUIDE.md
  - docs/contributing/ARCHITECTURE.md
  - docs/usage/FEATURES.md
  - .spectra.yaml
  - Cargo.toml
  - rustup-init.exe
  - src/core/mod.rs
  - src/core/tracking.rs
  - RTK_TOKEN_SAVINGS_GUIDE.md
  - docs/contributing/TECHNICAL.md
  - .github/workflows/release.yml
  - src/core/telemetry.rs
  - src/main.rs
  - README.md
  - docs/usage/TRACKING.md
  - RTK_TELEMETRY_AUDIT.md
  - src/core/README.md
  - PLAN_JAVA_TEST_SUPPORT.md
  - SECURITY.md
  - CLAUDE.md
  - src/core/config.rs
  - PLAN_REMOVE_TELEMETRY.md
-->

## 跨域依賴

| 方向 | 關聯規格 | 關聯欄位 |
|------|----------|----------|
| 約束 | `Cargo.toml` | `ureq`、`hostname` 依賴不應存在 |
| 約束 | `src/core/config.rs` | `Config` 結構體不應有 `telemetry` 欄位 |
| 約束 | `src/core/tracking.rs` | 不應有僅供遙測使用的方法 |
| 約束 | `.github/workflows/release.yml` | 不應有遙測環境變數 |

## 關鍵程式碼路徑

- `src/core/mod.rs` — 模組宣告，不應含 `pub mod telemetry`
- `src/core/config.rs` — 設定結構體，不應含 `TelemetryConfig`
- `src/core/tracking.rs` — 追蹤模組，僅保留共用方法
- `src/main.rs` — 主程式入口，不應參照遙測
- `Cargo.toml` — 依賴宣告，不應含 HTTP 客戶端套件
