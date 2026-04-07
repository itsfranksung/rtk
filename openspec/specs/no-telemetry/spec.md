# no-telemetry Specification

## Purpose

TBD - created by archiving change 'remove-telemetry'. Update Purpose after archive.

## Requirements

### Requirement: No telemetry module in binary

The RTK binary SHALL NOT contain any telemetry module, telemetry function, or telemetry-related code path. The `src/core/telemetry.rs` file SHALL NOT exist in the source tree.

#### Scenario: Telemetry module removed from source

- **WHEN** the source tree is inspected
- **THEN** `src/core/telemetry.rs` SHALL NOT exist
- **AND** `src/core/mod.rs` SHALL NOT contain `pub mod telemetry`

#### Scenario: No telemetry call site in main

- **WHEN** `src/main.rs` is inspected
- **THEN** it SHALL NOT contain any reference to `telemetry::maybe_ping` or `core::telemetry`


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
### Requirement: No HTTP client dependency

The RTK binary SHALL NOT depend on `ureq` or `hostname` crates. These crates SHALL be removed from `Cargo.toml`.

#### Scenario: ureq removed from dependencies

- **WHEN** `Cargo.toml` is inspected
- **THEN** it SHALL NOT list `ureq` as a dependency

#### Scenario: hostname removed from dependencies

- **WHEN** `Cargo.toml` is inspected
- **THEN** it SHALL NOT list `hostname` as a dependency

#### Scenario: Binary contains no HTTP client symbols

- **WHEN** the release binary is built and inspected with `strings`
- **THEN** it SHALL NOT contain the strings `telemetry.rtk-ai.app`, `X-RTK-Token`, or `ureq`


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
### Requirement: No telemetry configuration

The `Config` struct SHALL NOT contain a `telemetry` field. The `TelemetryConfig` struct and `telemetry_enabled()` function SHALL NOT exist.

#### Scenario: TelemetryConfig struct removed

- **WHEN** `src/core/config.rs` is inspected
- **THEN** it SHALL NOT contain `TelemetryConfig` struct definition
- **AND** it SHALL NOT contain `telemetry_enabled()` function definition
- **AND** the `Config` struct SHALL NOT have a `telemetry` field

#### Scenario: Existing user config with telemetry section

- **WHEN** a user's `config.toml` contains a `[telemetry]` section
- **AND** RTK loads the config
- **THEN** the config SHALL load successfully without error (serde ignores unknown fields)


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
### Requirement: No telemetry-only tracking methods

The `Tracker` struct SHALL NOT contain methods used exclusively by the telemetry module. Methods used by other modules (e.g., `gain.rs`) SHALL be preserved.

#### Scenario: Telemetry-only methods removed

- **WHEN** `src/core/tracking.rs` is inspected
- **THEN** it SHALL NOT contain `count_commands_since()` method
- **AND** it SHALL NOT contain `tokens_saved_24h()` method

#### Scenario: Shared methods preserved

- **WHEN** `src/core/tracking.rs` is inspected
- **THEN** it SHALL contain `top_commands()` method
- **AND** it SHALL contain `overall_savings_pct()` method
- **AND** it SHALL contain `total_tokens_saved()` method
- **AND** these methods SHALL NOT have "for telemetry" in their doc comments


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
### Requirement: No telemetry in CI/CD pipeline

The CI/CD pipeline SHALL NOT inject telemetry-related environment variables during build.

#### Scenario: Release workflow cleaned

- **WHEN** `.github/workflows/release.yml` is inspected
- **THEN** it SHALL NOT contain `RTK_TELEMETRY_URL` or `RTK_TELEMETRY_TOKEN` references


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
### Requirement: Documentation reflects no-telemetry state

All documentation SHALL accurately reflect that RTK performs no telemetry and makes no network calls.

#### Scenario: README privacy section updated

- **WHEN** `README.md` is inspected
- **THEN** it SHALL contain a privacy section stating RTK runs entirely locally with no telemetry

#### Scenario: No telemetry references in docs

- **WHEN** documentation files (SECURITY.md, ARCHITECTURE.md, TECHNICAL.md, FEATURES.md, TRACKING.md, src/core/README.md) are inspected
- **THEN** they SHALL NOT describe telemetry as an active feature or configuration option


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
### Requirement: Build succeeds after removal

The project SHALL compile successfully and all tests SHALL pass after telemetry removal.

#### Scenario: Clean build

- **WHEN** `cargo build --release` is executed
- **THEN** it SHALL succeed with no errors

#### Scenario: All tests pass

- **WHEN** `cargo test --all` is executed
- **THEN** all tests SHALL pass (telemetry tests are removed with the module)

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