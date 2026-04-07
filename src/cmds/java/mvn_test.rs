//! Filters `mvn test` output to show only Surefire failures and a summary line.

use crate::core::{tracking, utils::resolved_command};
use anyhow::{Context, Result};
use lazy_static::lazy_static;
use regex::Regex;
use std::ffi::OsString;

/// Run `mvn test [args]` and filter through the Surefire parser.
pub fn run(args: &[String], verbose: u8) -> Result<i32> {
    let timer = tracking::TimedExecution::start();

    let mut cmd = resolved_command("mvn");
    cmd.arg("test");
    for arg in args {
        cmd.arg(arg);
    }

    if verbose > 0 {
        eprintln!("Running: mvn test {}", args.join(" "));
    }

    let output = cmd
        .output()
        .context("Failed to execute mvn test")?;

    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    let raw = format!("{}{}", stdout, stderr);

    let exit_code = crate::core::utils::exit_code_from_output(&output, "mvn test");

    let filtered = filter_surefire_output(&raw);
    if let Some(hint) = crate::core::tee::tee_and_hint(&raw, "mvn test", exit_code) {
        println!("{}\n{}", filtered, hint);
    } else {
        println!("{}", filtered);
    }

    timer.track("mvn test", "rtk mvn test", &raw, &filtered);

    if exit_code != 0 {
        std::process::exit(exit_code);
    }
    Ok(0)
}

/// Passthrough for non-test mvn subcommands — applies TOML filter if available.
pub fn run_other(args: &[OsString], verbose: u8) -> Result<i32> {
    if args.is_empty() {
        anyhow::bail!("mvn: no subcommand specified");
    }

    let timer = tracking::TimedExecution::start();
    let subcommand = args[0].to_string_lossy();
    let full_args: Vec<String> = args.iter().map(|a| a.to_string_lossy().into_owned()).collect();
    let raw_command = format!("mvn {}", full_args.join(" "));

    if verbose > 0 {
        eprintln!("Running: {}", raw_command);
    }

    // Check for a TOML filter match (e.g., mvn-build.toml covers compile/package/clean/install)
    let toml_match = crate::core::toml_filter::find_matching_filter(&raw_command);

    let mut cmd = resolved_command("mvn");
    for arg in args {
        cmd.arg(arg);
    }

    let output = cmd
        .output()
        .with_context(|| format!("Failed to run mvn {}", subcommand))?;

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
        timer.track(&raw_command, &format!("rtk mvn {}", subcommand), &stdout, &stdout);
    }

    if exit_code != 0 {
        std::process::exit(exit_code);
    }
    Ok(0)
}

// ── State machine ─────────────────────────────────────────────────────────────

#[derive(Debug, PartialEq)]
enum SurefireState {
    Scanning,
    InTests,
    InFailure,
}

/// Parse Maven Surefire test output, returning only failures and summary.
pub fn filter_surefire_output(output: &str) -> String {
    lazy_static! {
        static ref RE_TESTS_HEADER: Regex = Regex::new(r"T E S T S").unwrap();
        static ref RE_RESULTS_LINE: Regex =
            Regex::new(r"Tests run:\s*(\d+),\s*Failures:\s*(\d+),\s*Errors:\s*(\d+),\s*Skipped:\s*(\d+)").unwrap();
        static ref RE_FAILURE_METHOD: Regex =
            Regex::new(r"^\[INFO\]\s+(\S+)\s+--\s+Time elapsed:.*<<<\s*(FAIL|ERROR)").unwrap();
        static ref RE_FAILURE_MARKER: Regex =
            Regex::new(r"<<<\s*(FAILURE|ERROR)!").unwrap();
        static ref RE_STACK_AT: Regex = Regex::new(r"^\s+at\s+").unwrap();
        static ref RE_CAUSED_BY: Regex = Regex::new(r"^Caused by:").unwrap();
        static ref RE_INFO_SEPARATOR: Regex = Regex::new(r"^\[INFO\]\s*-{3,}").unwrap();
        static ref RE_INFO_EMPTY: Regex = Regex::new(r"^\[INFO\]\s*$").unwrap();
        static ref RE_INFO_BUILDING: Regex = Regex::new(r"^\[INFO\] (Building|Downloading|Downloaded)\s").unwrap();
        static ref RE_INFO_PLUGIN: Regex = Regex::new(r"^\[INFO\] ---\s+maven-").unwrap();
        static ref RE_RUNNING: Regex = Regex::new(r"^\[INFO\] Running\s+(\S+)").unwrap();
    }

    let mut state = SurefireState::Scanning;
    let mut total_run = 0usize;
    let mut total_failures = 0usize;
    let mut total_errors = 0usize;
    let mut total_skipped = 0usize;
    let mut failures: Vec<FailureEntry> = Vec::new();
    let mut current_failure: Option<FailureEntry> = None;
    let mut stack_depth = 0usize;

    for line in output.lines() {
        // Skip known noise lines in all states
        if RE_INFO_SEPARATOR.is_match(line)
            || RE_INFO_EMPTY.is_match(line)
            || RE_INFO_BUILDING.is_match(line)
        {
            continue;
        }

        match state {
            SurefireState::Scanning => {
                if RE_TESTS_HEADER.is_match(line) {
                    state = SurefireState::InTests;
                }
            }
            SurefireState::InTests => {
                // Lines with "Time elapsed" are per-class summaries — skip counting, fall through.
                // Final summary lines (no "Time elapsed") trigger state transition to Scanning.
                if let Some(caps) = RE_RESULTS_LINE.captures(line) {
                    if !line.contains("Time elapsed") {
                        total_run += caps[1].parse::<usize>().unwrap_or(0);
                        total_failures += caps[2].parse::<usize>().unwrap_or(0);
                        total_errors += caps[3].parse::<usize>().unwrap_or(0);
                        total_skipped += caps[4].parse::<usize>().unwrap_or(0);
                        state = SurefireState::Scanning;
                        continue;
                    }
                    // Per-class line — fall through to check for per-method failure
                }

                // Per-method failure: "[INFO] com.example.Foo.testBar -- Time elapsed: ... <<< FAILURE!"
                if RE_FAILURE_METHOD.is_match(line) {
                    let name = RE_FAILURE_METHOD
                        .captures(line)
                        .map(|c| c[1].to_string())
                        .unwrap_or_else(|| "unknown".to_string());
                    current_failure = Some(FailureEntry {
                        name,
                        message: String::new(),
                        location: String::new(),
                    });
                    state = SurefireState::InFailure;
                    stack_depth = 0;
                }
            }
            SurefireState::InFailure => {
                if let Some(ref mut entry) = current_failure {
                    if RE_STACK_AT.is_match(line) {
                        if stack_depth == 0 {
                            // First "at" line is the source location
                            entry.location = extract_location(line);
                        }
                        stack_depth += 1;
                        if stack_depth >= 5 {
                            // Collected enough stack frames — save and return to InTests
                            failures.push(current_failure.take().unwrap());
                            state = SurefireState::InTests;
                        }
                    } else if RE_CAUSED_BY.is_match(line) {
                        // Additional cause info — skip
                    } else if line.trim().is_empty() || line.starts_with("[INFO]") {
                        // End of this failure block
                        failures.push(current_failure.take().unwrap());
                        state = SurefireState::InTests;
                    } else if entry.message.is_empty() {
                        // First non-stack line after failure marker is the exception message
                        entry.message = truncate_message(line);
                    }
                }
            }
        }
    }

    // Flush any in-progress failure
    if let Some(entry) = current_failure {
        failures.push(entry);
    }

    build_summary(total_run, total_failures + total_errors, total_skipped, &failures, "mvn test")
}

/// Parse a `Tests run:` line and return (run, failures, errors, skipped).
pub(crate) fn parse_surefire_summary(line: &str) -> (usize, usize, usize, usize) {
    lazy_static! {
        static ref RE: Regex =
            Regex::new(r"Tests run:\s*(\d+),\s*Failures:\s*(\d+),\s*Errors:\s*(\d+),\s*Skipped:\s*(\d+)").unwrap();
    }
    RE.captures(line)
        .map(|c| {
            (
                c[1].parse().unwrap_or(0),
                c[2].parse().unwrap_or(0),
                c[3].parse().unwrap_or(0),
                c[4].parse().unwrap_or(0),
            )
        })
        .unwrap_or((0, 0, 0, 0))
}

// ── Shared helpers ─────────────────────────────────────────────────────────────

struct FailureEntry {
    name: String,
    message: String,
    location: String,
}

fn extract_location(at_line: &str) -> String {
    // "    at com.example.AppTest.testSomething(AppTest.java:15)"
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

pub(crate) fn build_summary(
    total_run: usize,
    failed: usize,
    skipped: usize,
    failures: &[FailureEntry],
    prefix: &str,
) -> String {
    let passed = total_run.saturating_sub(failed).saturating_sub(skipped);

    if total_run == 0 {
        return format!("{}: no tests found", prefix);
    }

    let summary = if failed == 0 && skipped == 0 {
        format!("{}: {} passed", prefix, passed)
    } else if failed == 0 {
        format!("{}: {} passed, {} skipped", prefix, passed, skipped)
    } else if skipped == 0 {
        format!("{}: {} passed, {} failed", prefix, passed, failed)
    } else {
        format!("{}: {} passed, {} failed, {} skipped", prefix, passed, failed, skipped)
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
    fn test_parse_surefire_summary_basic() {
        let line = "[INFO] Tests run: 25, Failures: 2, Errors: 0, Skipped: 1";
        let (run, fail, err, skip) = parse_surefire_summary(line);
        assert_eq!(run, 25);
        assert_eq!(fail, 2);
        assert_eq!(err, 0);
        assert_eq!(skip, 1);
    }

    #[test]
    fn test_parse_surefire_summary_no_match() {
        let (run, fail, err, skip) = parse_surefire_summary("some other line");
        assert_eq!((run, fail, err, skip), (0, 0, 0, 0));
    }

    #[test]
    fn test_filter_surefire_all_pass() {
        let input = include_str!("../../../tests/fixtures/java/mvn_test_all_pass.txt");
        let output = filter_surefire_output(input);
        assert!(output.contains("passed"), "Expected 'passed' in: {}", output);
        assert!(!output.contains("failed"), "Should not contain 'failed': {}", output);
        assert!(!output.contains("[INFO] ---"), "Should strip separators");
        assert!(!output.contains("Downloading"), "Should strip download lines");
    }

    #[test]
    fn test_filter_surefire_with_failures() {
        let input = include_str!("../../../tests/fixtures/java/mvn_test_failures.txt");
        let output = filter_surefire_output(input);
        assert!(output.contains("failed"), "Expected 'failed' in: {}", output);
        assert!(output.contains("[FAIL]"), "Expected '[FAIL]' marker");
        assert!(output.contains("Failures:"), "Expected 'Failures:' section");
    }

    #[test]
    fn test_filter_surefire_multi_module() {
        let input = include_str!("../../../tests/fixtures/java/mvn_test_multi_module.txt");
        let output = filter_surefire_output(input);
        // Multi-module results should be aggregated
        assert!(output.starts_with("mvn test:"), "Expected summary prefix");
    }

    #[test]
    fn test_filter_surefire_no_tests() {
        let input = "[INFO] BUILD SUCCESS\n[INFO] Total time: 1.2 s\n";
        let output = filter_surefire_output(input);
        assert!(output.contains("no tests found"), "Expected 'no tests found': {}", output);
    }

    #[test]
    fn test_token_savings() {
        let input = include_str!("../../../tests/fixtures/java/mvn_test_failures.txt");
        let output = filter_surefire_output(input);
        let input_tokens = count_tokens(input);
        let output_tokens = count_tokens(&output);
        if input_tokens > 0 {
            let savings = 100.0 - (output_tokens as f64 / input_tokens as f64 * 100.0);
            assert!(
                savings >= 80.0,
                "Maven filter: expected >= 80% token savings, got {:.1}% (input={}, output={})",
                savings, input_tokens, output_tokens
            );
        }
    }
}
