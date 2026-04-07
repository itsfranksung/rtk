//! Filters `gradle test` output to show only failures and a summary line.

use crate::core::{tracking, utils::resolved_command};
use anyhow::{Context, Result};
use lazy_static::lazy_static;
use regex::Regex;
use std::ffi::OsString;
use std::path::Path;

/// Resolve the gradle executable: prefer wrapper scripts over system gradle.
fn resolve_gradle_cmd() -> std::process::Command {
    // Windows: prefer gradlew.bat, then gradle
    #[cfg(target_os = "windows")]
    {
        if Path::new("gradlew.bat").exists() {
            return std::process::Command::new("gradlew.bat");
        }
    }
    // Unix: prefer ./gradlew, then gradle from PATH
    #[cfg(not(target_os = "windows"))]
    {
        if Path::new("./gradlew").exists() {
            return std::process::Command::new("./gradlew");
        }
    }
    resolved_command("gradle")
}

/// Run `gradle test [args]` and filter through the Gradle test parser.
pub fn run(args: &[String], verbose: u8) -> Result<i32> {
    let timer = tracking::TimedExecution::start();

    let mut cmd = resolve_gradle_cmd();
    cmd.arg("test");
    for arg in args {
        cmd.arg(arg);
    }

    if verbose > 0 {
        eprintln!("Running: gradle test {}", args.join(" "));
    }

    let output = cmd
        .output()
        .context("Failed to execute gradle test")?;

    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    let raw = format!("{}{}", stdout, stderr);

    let exit_code = crate::core::utils::exit_code_from_output(&output, "gradle test");

    let filtered = filter_gradle_test_output(&raw);
    if let Some(hint) = crate::core::tee::tee_and_hint(&raw, "gradle test", exit_code) {
        println!("{}\n{}", filtered, hint);
    } else {
        println!("{}", filtered);
    }

    timer.track("gradle test", "rtk gradle test", &raw, &filtered);

    if exit_code != 0 {
        std::process::exit(exit_code);
    }
    Ok(0)
}

/// Passthrough for non-test gradle subcommands — applies TOML filter if available.
pub fn run_other(args: &[OsString], verbose: u8) -> Result<i32> {
    if args.is_empty() {
        anyhow::bail!("gradle: no subcommand specified");
    }

    let timer = tracking::TimedExecution::start();
    let full_args: Vec<String> = args.iter().map(|a| a.to_string_lossy().into_owned()).collect();
    let subcommand = &full_args[0];
    let raw_command = format!("gradle {}", full_args.join(" "));

    if verbose > 0 {
        eprintln!("Running: {}", raw_command);
    }

    let toml_match = crate::core::toml_filter::find_matching_filter(&raw_command);

    let mut cmd = resolve_gradle_cmd();
    for arg in args {
        cmd.arg(arg);
    }

    let output = cmd
        .output()
        .with_context(|| format!("Failed to run gradle {}", subcommand))?;

    let exit_code = crate::core::utils::exit_code_from_output(&output, &raw_command);
    let stdout = String::from_utf8_lossy(&output.stdout);

    if let Some(filter) = toml_match {
        let filtered = crate::core::toml_filter::apply_filter(filter, &stdout);
        println!("{}", filtered);
        timer.track(&raw_command, &format!("rtk:toml {}", raw_command), &stdout, &filtered);
    } else {
        print!("{}", stdout);
        let stderr = String::from_utf8_lossy(&output.stderr);
        eprint!("{}", stderr);
        timer.track(&raw_command, &format!("rtk gradle {}", subcommand), &stdout, &stdout);
    }

    if exit_code != 0 {
        std::process::exit(exit_code);
    }
    Ok(0)
}

// ── State machine ─────────────────────────────────────────────────────────────

#[derive(Debug, PartialEq)]
enum GradleState {
    Scanning,
    InTests,
    InFailure,
    InWhatWentWrong,
}

struct FailureEntry {
    name: String,
    message: String,
    location: String,
}

/// Parse Gradle test output, returning only failures and a summary.
pub fn filter_gradle_test_output(output: &str) -> String {
    lazy_static! {
        static ref RE_TASK_TEST: Regex =
            Regex::new(r"^> Task :[\w:]*test\b").unwrap();
        static ref RE_TEST_FAILED: Regex =
            Regex::new(r"^(\S.*?) > (\S.*?) FAILED$").unwrap();
        static ref RE_TEST_PASSED: Regex =
            Regex::new(r"^(\S.*?) > (\S.*?) PASSED$").unwrap();
        static ref RE_SUMMARY: Regex =
            Regex::new(r"^(\d+) tests? completed(?:, (\d+) failed)?").unwrap();
        static ref RE_STACK_AT: Regex = Regex::new(r"^\s+at\s+").unwrap();
        static ref RE_NOISE: Regex = Regex::new(
            r"^(> Configuring|> Resolving|Download(ing)?|Starting a Gradle Daemon|Daemon will|> Task :.*(UP-TO-DATE|NO-SOURCE|FROM-CACHE)|FAILURE: Build failed|BUILD (FAILED|SUCCESSFUL))"
        ).unwrap();
        static ref RE_WHAT_WENT_WRONG: Regex = Regex::new(r"^\* What went wrong:").unwrap();
        static ref RE_TRY: Regex = Regex::new(r"^\* Try:").unwrap();
    }

    let mut state = GradleState::Scanning;
    let mut total_completed = 0usize;
    let mut total_failed = 0usize;
    let mut failures: Vec<FailureEntry> = Vec::new();
    let mut current_failure: Option<FailureEntry> = None;

    for line in output.lines() {
        // Skip noise lines globally
        if RE_NOISE.is_match(line) {
            continue;
        }

        match state {
            GradleState::Scanning => {
                if RE_TASK_TEST.is_match(line) {
                    state = GradleState::InTests;
                }
            }
            GradleState::InTests => {
                if RE_WHAT_WENT_WRONG.is_match(line) {
                    state = GradleState::InWhatWentWrong;
                    continue;
                }
                if let Some(caps) = RE_SUMMARY.captures(line) {
                    let completed: usize = caps[1].parse().unwrap_or(0);
                    let failed: usize = caps.get(2)
                        .and_then(|m| m.as_str().parse().ok())
                        .unwrap_or(0);
                    total_completed += completed;
                    total_failed += failed;
                    state = GradleState::Scanning;
                    continue;
                }
                if let Some(caps) = RE_TEST_FAILED.captures(line) {
                    let name = format!("{} > {}", &caps[1], &caps[2]);
                    current_failure = Some(FailureEntry {
                        name,
                        message: String::new(),
                        location: String::new(),
                    });
                    state = GradleState::InFailure;
                }
                // PASSED lines are counted via summary, no action needed
            }
            GradleState::InFailure => {
                if let Some(ref mut entry) = current_failure {
                    if RE_STACK_AT.is_match(line) {
                        if entry.location.is_empty() {
                            entry.location = extract_location(line);
                        }
                    } else if line.trim().is_empty() {
                        failures.push(current_failure.take().unwrap());
                        state = GradleState::InTests;
                    } else if entry.message.is_empty() && !RE_STACK_AT.is_match(line) {
                        entry.message = truncate_message(line);
                    }
                }
                // Check for next failure or summary
                if let Some(caps) = RE_TEST_FAILED.captures(line) {
                    if current_failure.is_none() {
                        let name = format!("{} > {}", &caps[1], &caps[2]);
                        current_failure = Some(FailureEntry {
                            name,
                            message: String::new(),
                            location: String::new(),
                        });
                    }
                }
            }
            GradleState::InWhatWentWrong => {
                if RE_TRY.is_match(line) || line.trim().is_empty() {
                    state = GradleState::Scanning;
                }
                // Skip everything in this state
            }
        }
    }

    // Flush pending failure
    if let Some(entry) = current_failure {
        failures.push(entry);
    }

    build_summary(total_completed, total_failed, &failures)
}

fn extract_location(at_line: &str) -> String {
    if let Some(start) = at_line.rfind('(') {
        if let Some(end) = at_line.rfind(')') {
            return at_line[start + 1..end].to_string();
        }
    }
    String::new()
}

fn truncate_message(msg: &str) -> String {
    let trimmed = msg.trim();
    if trimmed.len() > 120 {
        format!("{}...", &trimmed[..117])
    } else {
        trimmed.to_string()
    }
}

fn build_summary(total: usize, failed: usize, failures: &[FailureEntry]) -> String {
    let passed = total.saturating_sub(failed);

    if total == 0 {
        return "gradle test: no tests found".to_string();
    }

    let summary = if failed == 0 {
        format!("gradle test: {} passed", passed)
    } else {
        format!("gradle test: {} passed, {} failed", passed, failed)
    };

    if failures.is_empty() {
        return summary;
    }

    let mut out = format!("{}\n\nFailures:", summary);
    for (i, f) in failures.iter().enumerate() {
        out.push_str(&format!("\n{}. [FAIL] {}", i + 1, f.name));
        if !f.message.is_empty() {
            out.push_str(&format!("\n   {}", f.message));
        }
        if !f.location.is_empty() {
            out.push_str(&format!("\n   at {}", f.location));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn count_tokens(text: &str) -> usize {
        text.split_whitespace().count()
    }

    #[test]
    fn test_filter_gradle_all_pass() {
        let input = include_str!("../../../tests/fixtures/java/gradle_test_all_pass.txt");
        let output = filter_gradle_test_output(input);
        assert!(output.contains("passed"), "Expected 'passed' in: {}", output);
        assert!(!output.contains("failed"), "Should not contain 'failed': {}", output);
        assert!(!output.contains("UP-TO-DATE"), "Should strip UP-TO-DATE tasks");
    }

    #[test]
    fn test_filter_gradle_with_failures() {
        let input = include_str!("../../../tests/fixtures/java/gradle_test_failures.txt");
        let output = filter_gradle_test_output(input);
        assert!(output.contains("failed"), "Expected 'failed' in: {}", output);
        assert!(output.contains("[FAIL]"), "Expected '[FAIL]' marker");
    }

    #[test]
    fn test_filter_gradle_no_tests() {
        let input = "BUILD SUCCESSFUL in 3s\n7 actionable tasks: 7 up-to-date\n";
        let output = filter_gradle_test_output(input);
        assert!(output.contains("no tests found"), "Expected 'no tests found': {}", output);
    }

    #[test]
    fn test_token_savings() {
        let input = include_str!("../../../tests/fixtures/java/gradle_test_failures.txt");
        let output = filter_gradle_test_output(input);
        let input_tokens = count_tokens(input);
        let output_tokens = count_tokens(&output);
        if input_tokens > 0 {
            let savings = 100.0 - (output_tokens as f64 / input_tokens as f64 * 100.0);
            assert!(
                savings >= 80.0,
                "Gradle filter: expected >= 80% token savings, got {:.1}% (input={}, output={})",
                savings, input_tokens, output_tokens
            );
        }
    }
}
