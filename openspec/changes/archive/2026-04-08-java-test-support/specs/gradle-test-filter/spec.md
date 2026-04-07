## ADDED Requirements

### Requirement: Gradle test command routing

`rtk gradle test [args]` SHALL execute the Gradle test command, capture stdout and stderr, and pass the combined output through the Gradle test filter before displaying the result. On Unix, RTK SHALL use `gradle` from PATH. On Windows, RTK SHALL detect and prefer `gradlew.bat` in the project directory, falling back to `gradle` from PATH. Non-test subcommands (`rtk gradle build`, etc.) SHALL fall through to the existing `gradle.toml` TOML passthrough filter.

#### Scenario: Direct gradle test invocation

- **WHEN** user runs `rtk gradle test`
- **THEN** RTK executes `gradle test`, filters the output through the Gradle test parser, and displays the filtered result

#### Scenario: gradlew wrapper invocation

- **WHEN** user runs `rtk gradle test` and `./gradlew` (Unix) or `gradlew.bat` (Windows) exists in the current directory
- **THEN** RTK uses the wrapper script instead of the system `gradle` binary

#### Scenario: Gradle test with arguments

- **WHEN** user runs `rtk gradle test --tests "com.example.FooTest"`
- **THEN** RTK passes all arguments to `gradle test` unchanged and filters the output

#### Scenario: Non-test subcommand passthrough

- **WHEN** user runs `rtk gradle build`
- **THEN** RTK routes to the existing `gradle.toml` TOML filter (not the test parser)

### Requirement: Gradle all-pass summary

When all tests pass, the filter SHALL produce a single summary line in the format `gradle test: N passed` where N is extracted from the `N tests completed, 0 failed` summary line.

#### Scenario: All tests pass

- **WHEN** Gradle test output contains `25 tests completed, 0 failed`
- **THEN** filtered output is `gradle test: 25 passed`

### Requirement: Gradle failure extraction

When tests fail, the filter SHALL display a summary line followed by a numbered list of failures. Each failure entry SHALL include: the `[FAIL]` prefix, the test class and method name (format: `ClassName > methodName`), the first line of the exception message, and the source location (file:line) from the stack trace.

#### Scenario: Single test failure

- **WHEN** Gradle output contains `AppTest > testSomething FAILED` followed by a stack trace
- **THEN** filtered output includes a numbered failure entry with `[FAIL] AppTest > testSomething`, the exception message, and source location

#### Scenario: Multiple failures

- **WHEN** Gradle output contains 3 test failures across different classes
- **THEN** filtered output lists all 3 failures numbered sequentially

### Requirement: Gradle multi-project aggregation

For Gradle multi-project builds, the filter SHALL accumulate test counts across all subprojects (each producing its own `> Task :subproject:test` section) and produce a single aggregated summary.

#### Scenario: Multi-project all pass

- **WHEN** Gradle output contains `:core:test` with 10 tests and `:app:test` with 15 tests, all passing
- **THEN** filtered output is `gradle test: 25 passed`

#### Scenario: Multi-project with failures

- **WHEN** `:core:test` has 10 passed and `:app:test` has 8 passed + 2 failed
- **THEN** filtered output shows `gradle test: 18 passed, 2 failed` followed by the failure list from `:app:test`

### Requirement: Gradle noise filtering

The filter SHALL remove all lines matching these patterns: `> Configuring project`, `> Resolving dependencies`, `Download(ing) http...`, `Starting a Gradle Daemon`, `> Task :xxx UP-TO-DATE` / `NO-SOURCE` / `FROM-CACHE`, `FAILURE: Build failed with an exception.`, and `* What went wrong:` / `* Try:` advice paragraphs.

#### Scenario: Build noise removed

- **WHEN** Gradle test output contains dependency resolution and Daemon startup lines mixed with test results
- **THEN** none of the noise lines appear in filtered output

### Requirement: Gradle token savings

The filter SHALL achieve at least 80% token savings on typical Gradle test output (measured as `1 - output_tokens / input_tokens` using whitespace-based token counting).

#### Scenario: All-pass token savings

- **WHEN** `gradle test` produces 2000+ tokens of output with all tests passing
- **THEN** filtered output contains fewer than 400 tokens (80%+ savings)

#### Scenario: Failure token savings

- **WHEN** `gradle test` produces 4000+ tokens with 3 test failures
- **THEN** filtered output contains fewer than 800 tokens (80%+ savings)

### Requirement: Gradle exit code propagation

When `gradle test` exits with a non-zero exit code, RTK SHALL propagate the same exit code via `std::process::exit()`.

#### Scenario: Test failure exit code

- **WHEN** `gradle test` exits with code 1 (test failures)
- **THEN** RTK exits with code 1

### Requirement: Gradle hook rewrite rule

`discover/rules.rs` SHALL contain an `RtkRule` that matches `^(\.?/?)gradlew?\s+test\b` and rewrites to `rtk gradle test` with category "Test" and savings_pct 90.0. The rule SHALL match `gradle test`, `gradlew test`, and `./gradlew test`.

#### Scenario: Hook rewrites gradle test

- **WHEN** Claude Code hook intercepts `gradle test`
- **THEN** the command is rewritten to `rtk gradle test`

#### Scenario: Hook rewrites gradlew test

- **WHEN** Claude Code hook intercepts `./gradlew test --tests "FooTest"`
- **THEN** the command is rewritten to `rtk gradle test --tests "FooTest"`
