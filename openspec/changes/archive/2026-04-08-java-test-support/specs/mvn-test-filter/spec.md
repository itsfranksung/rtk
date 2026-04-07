## ADDED Requirements

### Requirement: Maven test command routing

`rtk mvn test [args]` SHALL execute `mvn test [args]` via the underlying Maven binary, capture stdout and stderr, and pass the combined output through the Surefire filter before displaying the result. Non-test subcommands (`rtk mvn compile`, `rtk mvn package`, etc.) SHALL fall through to existing TOML passthrough filters.

#### Scenario: Direct mvn test invocation

- **WHEN** user runs `rtk mvn test`
- **THEN** RTK executes `mvn test`, filters the output through the Surefire parser, and displays the filtered result

#### Scenario: mvn test with additional arguments

- **WHEN** user runs `rtk mvn test -pl submodule -Dtest=FooTest`
- **THEN** RTK passes all arguments to `mvn test` unchanged and filters the output

#### Scenario: Non-test subcommand passthrough

- **WHEN** user runs `rtk mvn compile`
- **THEN** RTK routes to the existing `mvn-build.toml` TOML filter (not the Surefire parser)

### Requirement: Surefire all-pass summary

When all tests pass, the filter SHALL produce a single summary line in the format `mvn test: N passed` where N is the total number of tests extracted from the Surefire `Tests run:` summary line.

#### Scenario: All tests pass in single module

- **WHEN** Maven Surefire output contains `Tests run: 25, Failures: 0, Errors: 0, Skipped: 0`
- **THEN** filtered output is `mvn test: 25 passed`

#### Scenario: All tests pass with skipped tests

- **WHEN** Surefire output contains `Tests run: 25, Failures: 0, Errors: 0, Skipped: 3`
- **THEN** filtered output is `mvn test: 22 passed, 3 skipped`

### Requirement: Surefire failure extraction

When tests fail, the filter SHALL display a summary line followed by a numbered list of failures. Each failure entry SHALL include: the `[FAIL]` prefix, the fully-qualified test method name, the first line of the exception message, and the source location (file:line) extracted from the stack trace. Stack trace depth SHALL be limited to 5 frames maximum per failure.

#### Scenario: Single test failure

- **WHEN** Surefire output contains one test with `<<< FAILURE!` and a stack trace
- **THEN** filtered output contains the summary line and one numbered failure entry with test name, exception message, and source location

#### Scenario: Test error (not assertion failure)

- **WHEN** Surefire output contains a test with `<<< ERROR!` (e.g., NullPointerException)
- **THEN** the filter treats it identically to `<<< FAILURE!` and includes it in the failure list

#### Scenario: Multiple failures across classes

- **WHEN** Surefire output contains 3 failures across 2 test classes
- **THEN** filtered output lists all 3 failures numbered sequentially with their respective class names

### Requirement: Surefire multi-module aggregation

For Maven multi-module projects, the filter SHALL accumulate test counts across all modules (each module produces its own `T E S T S` section) and produce a single aggregated summary.

#### Scenario: Multi-module all pass

- **WHEN** Maven output contains 2 modules each with `Tests run: 10, Failures: 0, Errors: 0, Skipped: 0`
- **THEN** filtered output is `mvn test: 20 passed`

#### Scenario: Multi-module with failures in one module

- **WHEN** Module A has 10 passed and module B has 8 passed + 2 failed
- **THEN** filtered output shows `mvn test: 18 passed, 2 failed` followed by the failure list from module B

### Requirement: Surefire noise filtering

The filter SHALL remove all lines matching these patterns: `[INFO] ---` separator lines, `[INFO] Building...`, `[INFO] Downloading...`, `[INFO] Downloaded...`, Maven lifecycle plugin lines (`[INFO] --- maven-surefire-plugin:...`), and blank `[INFO]` lines.

#### Scenario: Build noise removed

- **WHEN** Surefire output contains 50 lines of `[INFO] Downloading...` and `[INFO] ---` separators mixed with test results
- **THEN** none of the noise lines appear in filtered output

### Requirement: Surefire token savings

The filter SHALL achieve at least 80% token savings on typical Maven test output (measured as `1 - output_tokens / input_tokens` using whitespace-based token counting).

#### Scenario: All-pass token savings

- **WHEN** `mvn test` produces 3000+ tokens of output with all tests passing
- **THEN** filtered output contains fewer than 600 tokens (80%+ savings)

#### Scenario: Failure token savings

- **WHEN** `mvn test` produces 5000+ tokens with 2 test failures
- **THEN** filtered output contains fewer than 1000 tokens (80%+ savings)

### Requirement: Maven exit code propagation

When `mvn test` exits with a non-zero exit code, RTK SHALL propagate the same exit code via `std::process::exit()`.

#### Scenario: Test failure exit code

- **WHEN** `mvn test` exits with code 1 (test failures)
- **THEN** RTK exits with code 1

#### Scenario: Build error exit code

- **WHEN** `mvn test` exits with code 1 (compilation error before tests)
- **THEN** RTK exits with code 1 and displays the error output

### Requirement: Maven hook rewrite rule

`discover/rules.rs` SHALL contain an `RtkRule` that matches `^mvn\s+test\b` and rewrites to `rtk mvn test` with category "Test" and savings_pct 90.0.

#### Scenario: Hook rewrites mvn test

- **WHEN** Claude Code hook intercepts `mvn test -pl core`
- **THEN** the command is rewritten to `rtk mvn test -pl core`

#### Scenario: Hook does not rewrite mvn compile

- **WHEN** Claude Code hook intercepts `mvn compile`
- **THEN** the existing `mvn compile` rule handles it (not the test rule)
