use std::fs;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;

static NEXT_ID: AtomicU64 = AtomicU64::new(0);

fn unique_temp_dir() -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("time went backwards")
        .as_nanos();
    let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!("sw-test-{}-{nanos}-{id}", std::process::id()))
}

fn prepare_workspace() -> PathBuf {
    let dir = unique_temp_dir();
    fs::create_dir_all(&dir).expect("failed to create temp dir");
    dir
}

fn run_in_dir(args: &[&str], dir: &Path) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_sw"))
        .args(args)
        .current_dir(dir)
        .output()
        .expect("failed to execute sw")
}

fn run_in_dir_with_stdin(args: &[&str], dir: &Path, stdin: &str) -> std::process::Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_sw"))
        .args(args)
        .current_dir(dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("failed to execute sw");

    child
        .stdin
        .as_mut()
        .expect("missing stdin pipe")
        .write_all(stdin.as_bytes())
        .expect("failed to write stdin");

    child.wait_with_output().expect("failed to read sw output")
}

fn run_in_dir_with_process_timeout(
    args: &[&str],
    dir: &Path,
    timeout: Duration,
) -> std::process::Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_sw"))
        .args(args)
        .current_dir(dir)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("failed to execute sw");

    let deadline = Instant::now() + timeout;
    loop {
        if let Some(_status) = child.try_wait().expect("failed to poll sw child") {
            return child.wait_with_output().expect("failed to read sw output");
        }

        if Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait_with_output();
            panic!("sw did not exit within {}", timeout.as_secs_f32());
        }

        thread::sleep(Duration::from_millis(25));
    }
}

fn run_in_dir_with_env(args: &[&str], dir: &Path, envs: &[(&str, &Path)]) -> std::process::Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_sw"));
    command.args(args).current_dir(dir);
    for (key, value) in envs {
        command.env(key, value);
    }
    command.output().expect("failed to execute sw")
}

fn write_runbook(dir: &Path, fixture_name: &str, target_name: &str) -> PathBuf {
    let source = Path::new("tests/fixtures").join(fixture_name);
    let target = dir.join(target_name);
    let contents = fs::read_to_string(source).expect("failed to read fixture");
    fs::write(&target, contents).expect("failed to write fixture");
    target
}

fn current_os_condition_value() -> &'static str {
    std::env::consts::OS
}

fn different_os_condition_value() -> &'static str {
    match std::env::consts::OS {
        "linux" => "macos",
        "macos" => "linux",
        "windows" => "linux",
        _ => "linux",
    }
}

fn serve_one_http_response(path: &str, status: &str, body: &str) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").expect("failed to bind test server");
    let address = listener
        .local_addr()
        .expect("failed to read test server address");
    let body = body.to_string();
    let status = status.to_string();

    thread::spawn(move || {
        let (mut stream, _) = listener.accept().expect("failed to accept test request");
        let mut buffer = [0_u8; 2048];
        let _ = stream.read(&mut buffer);
        let response = format!(
            "HTTP/1.1 {status}\r\nContent-Length: {}\r\nContent-Type: text/plain; charset=utf-8\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        stream
            .write_all(response.as_bytes())
            .expect("failed to write test response");
    });

    format!("http://{address}{path}")
}

#[test]
fn run_executes_only_matching_execute_when_os_command_but_renders_both() {
    let dir = prepare_workspace();
    let matching_os = current_os_condition_value();
    let skipped_os = different_os_condition_value();
    let runbook = format!(
        r#"entries:
  - type: Command
    execute_when:
      fact: os
      equals: {matching_os}
    commands: |
      printf executed > matching.txt
    output:
      stream: stdout

  - type: Command
    execute_when:
      fact: os
      equals: {skipped_os}
    commands: |
      printf skipped > skipped.txt
    output:
      stream: stdout
"#
    );
    fs::write(dir.join("sw-runbook.yaml"), runbook).expect("failed to write runbook");

    let output = run_in_dir(&["run"], &dir);

    assert!(output.status.success());
    assert_eq!(
        fs::read_to_string(dir.join("matching.txt")).expect("missing matching side effect"),
        "executed"
    );
    assert!(!dir.join("skipped.txt").exists());
    let readme = fs::read_to_string(dir.join("README.md")).expect("missing README");
    assert!(readme.contains("printf executed > matching.txt"));
    assert!(readme.contains("printf skipped > skipped.txt"));
    assert!(!readme.contains("Skipped:"));
}

fn create_fake_java_home(dir: &Path, folder_name: &str, version: &str) -> PathBuf {
    create_fake_java_home_with_version_output(
        dir,
        folder_name,
        &format!("openjdk version \"{version}.0.1\"\nFake Java"),
    )
}

fn create_fake_java_home_with_version_output(
    dir: &Path,
    folder_name: &str,
    version_output: &str,
) -> PathBuf {
    let java_home = dir.join(folder_name);
    let bin_dir = java_home.join("bin");
    fs::create_dir_all(&bin_dir).expect("failed to create fake java bin dir");
    let java_path = bin_dir.join("java");
    fs::write(
        &java_path,
        format!("#!/bin/sh\ncat >&2 <<'EOF'\n{version_output}\nEOF\n"),
    )
    .expect("failed to write fake java");
    #[cfg(unix)]
    {
        let mut permissions = fs::metadata(&java_path)
            .expect("missing fake java metadata")
            .permissions();
        permissions.set_mode(0o755);
        fs::set_permissions(&java_path, permissions).expect("failed to make fake java executable");
    }
    java_home
}

fn write_text_file(dir: &Path, relative_path: &str, contents: &str) {
    let path = dir.join(relative_path);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).expect("failed to create parent directory");
    }
    fs::write(path, contents).expect("failed to write text file");
}

fn process_is_running(dir: &Path, pid: &str) -> bool {
    let output = Command::new("sh")
        .arg("-lc")
        .arg(format!("ps -o stat= -p \"{pid}\" 2>/dev/null || true"))
        .current_dir(dir)
        .output()
        .expect("failed to probe process state");

    let state = String::from_utf8_lossy(&output.stdout).trim().to_string();
    !state.is_empty() && !state.starts_with('Z')
}

#[test]
fn no_args_defaults_to_run_and_writes_readme() {
    let dir = prepare_workspace();
    write_runbook(&dir, "sw-runbook-run-success.json", "sw-runbook.json");

    let output = run_in_dir(&[], &dir);

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("Rendered runbook to README.md"));

    let readme = fs::read_to_string(dir.join("README.md")).expect("missing readme output");
    assert!(readme.starts_with(
        "<!-- Generated by Sociable Weaver (https://github.com/albertattard/sw). Manual edits will be overwritten when regenerated. -->\n\n"
    ));
    assert!(readme.contains("# Runbook execution"));
    assert!(readme.contains("```shell"));
    assert!(readme.contains("```\nHello there\n```"));
    assert!(!readme.contains("```text\nfirst\n```"));
    assert_eq!(
        fs::read_to_string(dir.join("sequence.txt")).expect("missing command side effect"),
        "first\nsecond\n"
    );
}

#[test]
fn run_command_writes_requested_output_file() {
    let dir = prepare_workspace();
    write_runbook(&dir, "sw-runbook-run-success.json", "example.json");

    let output = run_in_dir(
        &[
            "run",
            "--input-file",
            "example.json",
            "--output-format",
            "markdown",
            "--output-file",
            "custom.md",
        ],
        &dir,
    );

    assert!(output.status.success());
    let readme = fs::read_to_string(dir.join("custom.md")).expect("missing custom output");
    assert!(readme.starts_with(
        "<!-- Generated by Sociable Weaver (https://github.com/albertattard/sw). Manual edits will be overwritten when regenerated. -->\n\n"
    ));
    assert!(readme.contains("Captured output"));
    assert!(readme.contains("```\nHello there\n```"));
    assert!(!readme.contains("```text\nfirst\n```"));
}

#[test]
fn implicit_run_writes_requested_output_file() {
    let dir = prepare_workspace();
    write_runbook(&dir, "sw-runbook-run-success.json", "example.json");

    let output = run_in_dir(
        &[
            "--input-file",
            "example.json",
            "--output-format",
            "markdown",
            "--output-file",
            "implicit.md",
        ],
        &dir,
    );

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("Rendered runbook to implicit.md"));
    let readme = fs::read_to_string(dir.join("implicit.md")).expect("missing implicit output");
    assert!(readme.contains("Captured output"));
    assert!(!dir.join("README.md").exists());
}

#[test]
fn run_working_directory_sets_execution_root_for_runbook_relative_paths() {
    let dir = prepare_workspace();
    let runbook_dir = dir.join("runbook");
    let project_dir = dir.join("project");
    fs::create_dir_all(&runbook_dir).expect("failed to create runbook dir");
    fs::create_dir_all(project_dir.join("nested")).expect("failed to create project dir");
    fs::write(project_dir.join("source.txt"), "source from project\n")
        .expect("failed to write source file");
    fs::write(project_dir.join("patch.txt"), "old\n").expect("failed to write patch target");
    fs::write(
        runbook_dir.join("sw-runbook.yaml"),
        r#"entries:
  - type: DisplayFile
    path: source.txt

  - type: Patch
    path: patch.txt
    patch: |
      @@ -1 +1 @@
      -old
      +new

  - type: Command
    commands: |
      pwd > root-pwd.txt
      printf 'root\n' > root-command.txt
      cat patch.txt > patched-during-run.txt
    assert:
      checks:
        - source: file
          path: root-command.txt
          exists: true

  - type: Command
    working_directory: nested
    commands: |
      pwd > child-pwd.txt
      printf 'child\n' > child-command.txt
    assert:
      checks:
        - source: file
          path: child-command.txt
          exists: true
"#,
    )
    .expect("failed to write runbook");

    let input_file = runbook_dir
        .join("sw-runbook.yaml")
        .to_string_lossy()
        .to_string();
    let working_directory = project_dir.to_string_lossy().to_string();
    let output = run_in_dir(
        &[
            "run",
            "--input-file",
            &input_file,
            "--working-directory",
            &working_directory,
            "--output-file",
            "result.md",
        ],
        &dir,
    );

    assert!(output.status.success());
    assert!(dir.join("result.md").exists());
    assert!(!project_dir.join("result.md").exists());
    assert_eq!(
        fs::read_to_string(project_dir.join("root-command.txt"))
            .expect("missing root command side effect"),
        "root\n"
    );
    assert_eq!(
        fs::read_to_string(project_dir.join("patched-during-run.txt"))
            .expect("missing patched command output"),
        "new\n"
    );
    assert_eq!(
        fs::read_to_string(project_dir.join("patch.txt")).expect("missing restored patch target"),
        "old\n"
    );
    assert_eq!(
        fs::read_to_string(project_dir.join("nested/child-command.txt"))
            .expect("missing child command side effect"),
        "child\n"
    );
    let readme = fs::read_to_string(dir.join("result.md")).expect("missing rendered output");
    assert!(readme.contains("source from project"));
}

#[test]
fn implicit_run_accepts_working_directory() {
    let dir = prepare_workspace();
    let runbook_dir = dir.join("runbook");
    let project_dir = dir.join("project");
    fs::create_dir_all(&runbook_dir).expect("failed to create runbook dir");
    fs::create_dir_all(&project_dir).expect("failed to create project dir");
    fs::write(
        runbook_dir.join("sw-runbook.yaml"),
        r#"entries:
  - type: Command
    commands: |
      printf 'implicit\n' > implicit.txt
"#,
    )
    .expect("failed to write runbook");

    let input_file = runbook_dir
        .join("sw-runbook.yaml")
        .to_string_lossy()
        .to_string();
    let working_directory = project_dir.to_string_lossy().to_string();
    let output = run_in_dir(
        &[
            "--input-file",
            &input_file,
            "--working-directory",
            &working_directory,
            "--output-file",
            "implicit.md",
        ],
        &dir,
    );

    assert!(output.status.success());
    assert_eq!(
        fs::read_to_string(project_dir.join("implicit.txt")).expect("missing implicit side effect"),
        "implicit\n"
    );
}

#[test]
fn run_working_directory_fails_when_directory_is_missing() {
    let dir = prepare_workspace();
    write_runbook(&dir, "sw-runbook-run-success.json", "sw-runbook.json");

    let missing = dir.join("missing");
    let missing_arg = missing.to_string_lossy().to_string();
    let output = run_in_dir(&["run", "--working-directory", &missing_arg], &dir);

    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("Working directory"));
    assert!(stderr.contains("did not exist"));
}

#[test]
fn implicit_run_accepts_output_format() {
    let dir = prepare_workspace();
    write_runbook(&dir, "sw-runbook-run-success.json", "sw-runbook.json");

    let output = run_in_dir(&["--output-format", "markdown"], &dir);

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("Rendered runbook to README.md"));
    assert!(dir.join("README.md").exists());
}

#[test]
fn implicit_run_rejects_output_options_before_explicit_subcommand() {
    let dir = prepare_workspace();
    write_runbook(&dir, "sw-runbook-run-success.json", "sw-runbook.json");

    let output = run_in_dir(&["--output-file", "ignored.md", "validate"], &dir);

    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("Run output options such as --output-file and --output-format"));
    assert!(stderr.contains("Try `sw run --output-file <path>` instead."));
    assert!(!dir.join("ignored.md").exists());
}

#[test]
fn implicit_run_rejects_input_options_before_explicit_subcommand() {
    let dir = prepare_workspace();
    write_runbook(&dir, "sw-runbook-run-success.json", "sw-runbook.json");

    let output = run_in_dir(&["--working-directory", ".", "validate"], &dir);

    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains(
        "Run input options such as --input-file, --input-format, and --working-directory"
    ));
    assert!(stderr.contains("after the target subcommand"));
}

#[test]
fn run_command_accepts_yaml_input_file() {
    let dir = prepare_workspace();
    write_runbook(&dir, "sw-runbook-run-success.yaml", "example.yaml");

    let output = run_in_dir(&["run", "--input-file", "example.yaml"], &dir);

    assert!(output.status.success());
    let readme = fs::read_to_string(dir.join("README.md")).expect("missing readme output");
    assert!(readme.contains("# Runbook execution"));
    assert!(readme.contains("Captured output"));
}

#[test]
fn breakpoint_stops_run_successfully_and_skips_later_entries() {
    let dir = prepare_workspace();
    fs::write(
        dir.join("sw-runbook.yaml"),
        r#"entries:
  - type: Heading
    level: H1
    title: Breakpoint Demo

  - type: Command
    commands: |
      printf 'before\n' > sequence.txt
    cleanup: |
      printf 'cleanup\n' > cleanup.txt

  - type: Breakpoint
    message: Inspect generated output before continuing

  - type: Command
    commands: |
      printf 'after\n' >> sequence.txt

  - type: Markdown
    contents: This should not render.
"#,
    )
    .expect("failed to write runbook");

    let output = run_in_dir(&["run"], &dir);

    assert!(output.status.success());
    assert_eq!(
        fs::read_to_string(dir.join("sequence.txt")).expect("missing sequence"),
        "before\n"
    );
    assert_eq!(
        fs::read_to_string(dir.join("cleanup.txt")).expect("missing cleanup"),
        "cleanup\n"
    );
    let readme = fs::read_to_string(dir.join("README.md")).expect("missing readme output");
    assert!(readme.contains("# Breakpoint Demo"));
    assert!(readme.contains("> Breakpoint reached: Inspect generated output before continuing"));
    assert!(!readme.contains("This should not render."));
}

#[test]
fn breakpoint_preserves_unresolved_placeholders_from_skipped_later_captures() {
    let dir = prepare_workspace();
    fs::write(
        dir.join("sw-runbook.yaml"),
        r#"entries:
  - type: Markdown
    contents: |
      Captured later: @{later_value}

  - type: Breakpoint

  - type: Command
    commands: printf 'later\n'
    capture:
      - name: later_value
        source: stdout
        stage: raw
        pattern: '(later)'
"#,
    )
    .expect("failed to write runbook");

    let output = run_in_dir(&["run"], &dir);

    assert!(output.status.success());
    let readme = fs::read_to_string(dir.join("README.md")).expect("missing readme output");
    assert!(readme.contains("Captured later: @{later_value}"));
    assert!(readme.contains("> Breakpoint reached: Stop here"));
}

#[test]
fn preserve_on_failure_does_not_change_breakpoint_cleanup_behavior() {
    let dir = prepare_workspace();
    fs::write(
        dir.join("sw-runbook.yaml"),
        r#"entries:
  - type: Command
    commands: |
      printf 'before\n' > sequence.txt
    cleanup: |
      printf 'cleanup\n' > cleanup.txt

  - type: Breakpoint
    message: Stop after setup
"#,
    )
    .expect("failed to write runbook");

    let output = run_in_dir(&["run", "--preserve-on-failure"], &dir);

    assert!(output.status.success());
    assert_eq!(
        fs::read_to_string(dir.join("cleanup.txt")).expect("missing cleanup"),
        "cleanup\n"
    );
}

#[test]
fn run_command_accepts_scalar_prose_contents_in_yaml_input_file() {
    let dir = prepare_workspace();
    write_runbook(&dir, "sw-runbook-scalar-prose.yaml", "example.yaml");

    let output = run_in_dir(&["run", "--input-file", "example.yaml"], &dir);

    assert!(output.status.success());
    let readme = fs::read_to_string(dir.join("README.md")).expect("missing readme output");
    assert!(readme.contains("# Scalar prose"));
    assert!(readme.contains("This runbook verifies scalar prose support."));
    assert!(readme.contains("YAML block scalars should not need explicit arrays."));
    assert!(readme.contains("Environment marker file"));
    assert!(readme.contains("Must be available before the main workflow runs."));
    assert_eq!(
        fs::read_to_string(dir.join("prereq-order.txt")).expect("missing prereq-order.txt"),
        "prereq\nmain\n"
    );
}

#[test]
fn scalar_markdown_does_not_add_blank_line_before_following_heading() {
    let dir = prepare_workspace();
    fs::write(
        dir.join("example.yaml"),
        r#"entries:
  - type: Markdown
    contents: |
      First paragraph.

      Second paragraph.

  - type: Heading
    level: H2
    title: What you will learn
"#,
    )
    .expect("failed to write runbook");

    let output = run_in_dir(&["run", "--input-file", "example.yaml"], &dir);

    assert!(output.status.success());
    let readme = fs::read_to_string(dir.join("README.md")).expect("missing readme output");
    assert!(readme.contains("Second paragraph.\n\n## What you will learn"));
    assert!(!readme.contains("Second paragraph.\n\n\n## What you will learn"));
}

#[test]
fn run_command_accepts_json_runbook_from_stdin() {
    let dir = prepare_workspace();
    let stdin = fs::read_to_string("tests/fixtures/sw-runbook-run-success.json")
        .expect("failed to read fixture");

    let output = run_in_dir_with_stdin(&["run", "--input-file=-"], &dir, &stdin);

    assert!(output.status.success());
    let readme = fs::read_to_string(dir.join("README.md")).expect("missing readme output");
    assert!(readme.contains("# Runbook execution"));
    assert!(readme.contains("Captured output"));
}

#[test]
fn top_level_run_accepts_json_runbook_from_stdin() {
    let dir = prepare_workspace();
    let stdin = fs::read_to_string("tests/fixtures/sw-runbook-run-success.json")
        .expect("failed to read fixture");

    let output = run_in_dir_with_stdin(&["--input-file=-"], &dir, &stdin);

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("Rendered runbook to README.md"));
    let readme = fs::read_to_string(dir.join("README.md")).expect("missing readme output");
    assert!(readme.contains("# Runbook execution"));
}

#[test]
fn run_command_accepts_yaml_runbook_from_stdin_with_explicit_format() {
    let dir = prepare_workspace();
    let stdin = fs::read_to_string("tests/fixtures/sw-runbook-run-success.yaml")
        .expect("failed to read fixture");

    let output = run_in_dir_with_stdin(
        &["run", "--input-file=-", "--input-format=yaml"],
        &dir,
        &stdin,
    );

    assert!(output.status.success());
    let readme = fs::read_to_string(dir.join("README.md")).expect("missing readme output");
    assert!(readme.contains("# Runbook execution"));
    assert!(readme.contains("Captured output"));
}

#[test]
fn run_command_rejects_yaml_runbook_from_stdin_without_explicit_format() {
    let dir = prepare_workspace();
    let stdin = fs::read_to_string("tests/fixtures/sw-runbook-run-success.yaml")
        .expect("failed to read fixture");

    let output = run_in_dir_with_stdin(&["run", "--input-file=-"], &dir, &stdin);

    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("Invalid JSON in stdin"));
    assert!(!dir.join("README.md").exists());
}

#[test]
fn top_level_input_format_without_stdin_keeps_default_file_lookup() {
    let dir = prepare_workspace();
    write_runbook(&dir, "sw-runbook-run-success.json", "sw-runbook.json");

    let output = run_in_dir(&["--input-format=yaml"], &dir);

    assert!(output.status.success());
    let readme = fs::read_to_string(dir.join("README.md")).expect("missing readme output");
    assert!(readme.contains("# Runbook execution"));
}

#[test]
fn run_uses_yml_default_when_json_and_yaml_are_missing() {
    let dir = prepare_workspace();
    write_runbook(&dir, "sw-runbook-run-success.yaml", "sw-runbook.yml");

    let output = run_in_dir(&["run"], &dir);

    assert!(output.status.success());
    let readme = fs::read_to_string(dir.join("README.md")).expect("missing readme output");
    assert!(readme.contains("# Runbook execution"));
}

#[test]
fn run_fails_when_multiple_default_runbooks_exist() {
    let dir = prepare_workspace();
    write_runbook(&dir, "sw-runbook-run-success.json", "sw-runbook.json");
    write_runbook(&dir, "sw-runbook-run-success.yaml", "sw-runbook.yaml");

    let output = run_in_dir(&["run"], &dir);

    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("Multiple default runbooks found"));
    assert!(stderr.contains("sw-runbook.json"));
    assert!(stderr.contains("sw-runbook.yaml"));
    assert!(stderr.contains("Specify --input-file explicitly"));
    assert!(!dir.join("README.md").exists());
}

#[test]
fn verbose_run_reports_entry_progress_to_stderr() {
    let dir = prepare_workspace();
    write_runbook(&dir, "sw-runbook-run-success.json", "sw-runbook.json");

    let output = run_in_dir(&["run", "--verbose"], &dir);

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(stdout.trim(), "Rendered runbook to README.md");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("[1/5] Heading: Runbook execution (starting)"));
    assert!(stderr.contains("[1/5] Heading: Runbook execution ("));
    assert!(
        stderr.contains("[2/5] Markdown: This runbook verifies command execution and rendering. (")
    );
    assert!(stderr.contains("[3/5] Command: printf 'first\\n' > sequence.txt ("));
    assert!(stderr.contains(" / 30s)"));
    assert!(stderr.contains("Total run time: "));
    assert!(!stderr.contains("...)"));
}

#[test]
fn verbose_run_reports_total_time_after_command_failure() {
    let dir = prepare_workspace();
    write_runbook(&dir, "sw-runbook-run-failure.json", "sw-runbook.json");

    let output = run_in_dir(&["run", "--verbose"], &dir);

    assert_eq!(output.status.code(), Some(2));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("Total run time: "));
}

#[test]
fn start_at_skips_entries_before_selected_entry() {
    let dir = prepare_workspace();
    fs::write(
        dir.join("sw-runbook.yaml"),
        r#"entries:
  - type: Command
    commands: |
      printf 'first\n' > sequence.txt

  - type: Command
    commands: |
      printf 'second\n' > sequence.txt

  - type: Markdown
    contents: Rendered from entry three.
"#,
    )
    .expect("failed to write runbook");

    let output = run_in_dir(&["run", "--start-at", "2"], &dir);

    assert!(output.status.success());
    assert_eq!(
        fs::read_to_string(dir.join("sequence.txt")).expect("missing sequence"),
        "second\n"
    );
    let readme = fs::read_to_string(dir.join("README.md")).expect("missing readme output");
    assert!(!readme.contains("first"));
    assert!(readme.contains("second"));
    assert!(readme.contains("Rendered from entry three."));
}

#[test]
fn start_at_before_subcommand_uses_default_run_behavior() {
    let dir = prepare_workspace();
    fs::write(
        dir.join("sw-runbook.yaml"),
        r#"entries:
  - type: Command
    commands: |
      printf 'first\n' > sequence.txt

  - type: Command
    commands: |
      printf 'second\n' > sequence.txt
"#,
    )
    .expect("failed to write runbook");

    let output = run_in_dir(&["--start-at", "2"], &dir);

    assert!(output.status.success());
    assert_eq!(
        fs::read_to_string(dir.join("sequence.txt")).expect("missing sequence"),
        "second\n"
    );
}

#[test]
fn change_directory_sets_command_cleanup_and_assertion_context_without_rendering_shell_cd() {
    let dir = prepare_workspace();
    fs::create_dir_all(dir.join("project")).expect("failed to create project directory");
    fs::create_dir_all(dir.join("override")).expect("failed to create override directory");
    fs::write(
        dir.join("sw-runbook.yaml"),
        r#"entries:
  - type: ChangeDirectory
    path: project
    contents: |
      Commands run from @{directory}.

  - type: Command
    commands: |
      pwd
      printf command > command-marker.txt
    capture:
      - name: directory
        source: stdout
        stage: raw
        pattern: "(.+)"
    assert:
      checks:
        - source: file
          path: command-marker.txt
          exists: true
    cleanup: |
      printf cleanup > cleanup-marker.txt

  - type: Command
    working_directory: override
    commands: |
      printf override > override-marker.txt
"#,
    )
    .expect("failed to write runbook");

    let output = run_in_dir(&["run"], &dir);

    assert!(output.status.success());
    assert_eq!(
        fs::read_to_string(dir.join("project/command-marker.txt")).expect("missing command marker"),
        "command"
    );
    assert_eq!(
        fs::read_to_string(dir.join("project/cleanup-marker.txt")).expect("missing cleanup marker"),
        "cleanup"
    );
    assert_eq!(
        fs::read_to_string(dir.join("override/override-marker.txt"))
            .expect("missing override marker"),
        "override"
    );
    let readme = fs::read_to_string(dir.join("README.md")).expect("missing readme output");
    assert!(readme.contains("> Working directory: `project/`"));
    assert!(readme.contains("Commands run from"));
    assert!(readme.contains("project"));
    assert!(!readme.contains("cd project"));
}

#[test]
fn start_at_reconstructs_change_directory_context() {
    let dir = prepare_workspace();
    fs::create_dir_all(dir.join("project")).expect("failed to create project directory");
    fs::write(
        dir.join("sw-runbook.yaml"),
        r#"entries:
  - type: ChangeDirectory
    path: project
    contents: This entry is skipped.

  - type: Command
    commands: |
      printf resumed > resumed-marker.txt
"#,
    )
    .expect("failed to write runbook");

    let output = run_in_dir(&["run", "--start-at", "2"], &dir);

    assert!(output.status.success());
    assert_eq!(
        fs::read_to_string(dir.join("project/resumed-marker.txt")).expect("missing resumed marker"),
        "resumed"
    );
    let readme = fs::read_to_string(dir.join("README.md")).expect("missing readme output");
    assert!(!readme.contains("This entry is skipped."));
}

#[test]
fn start_at_rejects_zero() {
    let dir = prepare_workspace();
    write_runbook(&dir, "sw-runbook-run-success.json", "sw-runbook.json");

    let output = run_in_dir(&["run", "--start-at", "0"], &dir);

    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("--start-at must be a 1-based runbook entry number"));
}

#[test]
fn start_at_rejects_entry_after_end() {
    let dir = prepare_workspace();
    write_runbook(&dir, "sw-runbook-run-success.json", "sw-runbook.json");

    let output = run_in_dir(&["run", "--start-at", "6"], &dir);

    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("--start-at 6 is outside the runbook entry range 1..=5"));
}

#[test]
fn start_at_preserves_verbose_entry_numbers_and_total() {
    let dir = prepare_workspace();
    write_runbook(&dir, "sw-runbook-run-success.json", "sw-runbook.json");

    let output = run_in_dir(&["run", "--start-at", "4", "--verbose"], &dir);

    assert!(output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(!stderr.contains("[1/5]"));
    assert!(stderr.contains("[4/5] Command: printf 'second\\n' >> sequence.txt"));
    assert!(stderr.contains("[5/5] Command: printf 'Hello there\\n'"));
}

#[test]
fn start_at_skips_prerequisites_before_selected_entry() {
    let dir = prepare_workspace();
    fs::write(
        dir.join("sw-runbook.yaml"),
        r#"entries:
  - type: Prerequisite
    checks:
      - kind: command
        name: Skipped prerequisite
        contents:
          - Skipped prerequisite
        commands: |
          exit 1
        help: This skipped prerequisite should not fail the run.

  - type: Command
    commands: |
      printf 'started\n' > sequence.txt
"#,
    )
    .expect("failed to write runbook");

    let output = run_in_dir(&["run", "--start-at", "2"], &dir);

    assert!(output.status.success());
    assert_eq!(
        fs::read_to_string(dir.join("sequence.txt")).expect("missing sequence"),
        "started\n"
    );
}

#[test]
fn verbose_flag_before_subcommand_uses_default_run_behavior() {
    let dir = prepare_workspace();
    write_runbook(&dir, "sw-runbook-run-success.json", "sw-runbook.json");

    let output = run_in_dir(&["--verbose"], &dir);

    assert!(output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("[1/5] Heading: Runbook execution (starting)"));
    assert!(stderr.contains("[1/5] Heading: Runbook execution ("));
    assert!(stderr.contains("[5/5] Command: printf 'Hello there\\n' ("));
    assert!(stderr.contains("Total run time: "));
}

#[test]
fn verbose_plain_mode_reports_start_and_completion_lines() {
    let dir = prepare_workspace();
    write_runbook(&dir, "sw-runbook-run-success.json", "sw-runbook.json");

    let output = run_in_dir(&["run", "--verbose", "--verbose-mode=plain"], &dir);

    assert!(output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("[1/5] Heading: Runbook execution (starting)"));
    assert!(stderr.contains(
        "[2/5] Markdown: This runbook verifies command execution and rendering. (starting)"
    ));
    assert!(stderr.contains("[3/5] Command: printf 'first\\n' > sequence.txt (starting / 30s)"));
    assert!(stderr.contains("[3/5] Command: printf 'first\\n' > sequence.txt ("));
    assert!(stderr.contains(" / 30s)"));
    assert!(stderr.contains("Total run time: "));
}

#[test]
fn verbose_plain_mode_before_subcommand_uses_default_run_behavior() {
    let dir = prepare_workspace();
    write_runbook(&dir, "sw-runbook-run-success.json", "sw-runbook.json");

    let output = run_in_dir(&["--verbose", "--verbose-mode=plain"], &dir);

    assert!(output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("[1/5] Heading: Runbook execution (starting)"));
    assert!(stderr.contains("[5/5] Command: printf 'Hello there\\n' (starting / 30s)"));
    assert!(stderr.contains("Total run time: "));
}

#[test]
fn debug_run_reports_rewrite_and_capture_diagnostics_to_stderr() {
    let dir = prepare_workspace();
    write_runbook(
        &dir,
        "sw-runbook-run-rewrite-generated-capture-pair.json",
        "sw-runbook.json",
    );

    let output = run_in_dir(&["run", "--debug"], &dir);

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(stdout.trim(), "Rendered runbook to README.md");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("[debug] Command entry:"));
    assert!(stderr.contains("[debug] Raw stdout:"));
    assert!(stderr.contains("audio file> target/audio/audio_20260312_142351.mp3"));
    assert!(stderr.contains("[debug] Rewrite datetime_shift pattern: audio_\\d{8}_\\d{6}"));
    assert!(stderr.contains("[debug] Rewrite datetime_shift match count: 1"));
    assert!(stderr.contains("[debug] Rewritten rendered output stream:"));
    assert!(stderr.contains("audio file> target/audio/audio_20770427_123456.mp3"));
    assert!(
        stderr.contains("[debug] Generated capture audio_path_1_original = audio_20260312_142351")
    );
    assert!(
        stderr.contains("[debug] Generated capture audio_path_1_rewritten = audio_20770427_123456")
    );
}

#[test]
fn debug_flag_before_subcommand_uses_default_run_behavior() {
    let dir = prepare_workspace();
    write_runbook(
        &dir,
        "sw-runbook-run-rewrite-generated-capture-pair.json",
        "sw-runbook.json",
    );

    let output = run_in_dir(&["--debug"], &dir);

    assert!(output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("[debug] Command entry:"));
    assert!(stderr.contains("[debug] Rewritten rendered output stream:"));
}

#[test]
fn command_scoped_debug_only_emits_diagnostics_for_flagged_commands() {
    let dir = prepare_workspace();
    write_runbook(
        &dir,
        "sw-runbook-run-command-scoped-debug.json",
        "sw-runbook.json",
    );

    let output = run_in_dir(&["run"], &dir);

    assert!(output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(stderr.matches("[debug] Command entry:").count(), 1);
    assert!(stderr.contains("beta"));
    assert!(!stderr.contains("alpha"));
}

#[test]
fn global_debug_still_emits_diagnostics_for_all_commands() {
    let dir = prepare_workspace();
    write_runbook(
        &dir,
        "sw-runbook-run-command-scoped-debug.json",
        "sw-runbook.json",
    );

    let output = run_in_dir(&["run", "--debug"], &dir);

    assert!(output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(stderr.matches("[debug] Command entry:").count(), 2);
    assert!(stderr.contains("alpha"));
    assert!(stderr.contains("beta"));
}

#[test]
fn generated_marker_appears_before_rendered_entries() {
    let dir = prepare_workspace();
    write_runbook(&dir, "sw-runbook-run-success.json", "sw-runbook.json");

    let output = run_in_dir(&["run"], &dir);

    assert!(output.status.success());
    let readme = fs::read_to_string(dir.join("README.md")).expect("missing readme output");
    let marker = "<!-- Generated by Sociable Weaver (https://github.com/albertattard/sw). Manual edits will be overwritten when regenerated. -->";
    assert!(readme.starts_with(marker));
    assert!(readme.contains(&format!("{marker}\n\n# Runbook execution")));
}

#[test]
fn patch_entry_applies_during_run_and_restores_after_success() {
    let dir = prepare_workspace();
    write_runbook(&dir, "sw-runbook-run-patch-success.json", "sw-runbook.json");
    write_text_file(&dir, "demo.txt", "before\n");

    let output = run_in_dir(&["run"], &dir);

    assert!(output.status.success());
    let readme = fs::read_to_string(dir.join("README.md")).expect("missing readme");
    assert!(readme.contains("```diff"));
    assert!(readme.contains("+after"));
    assert!(readme.contains("Patched file contents"));
    assert!(readme.contains("```\nafter\n```"));
    assert_eq!(
        fs::read_to_string(dir.join("demo.txt")).expect("missing restored file"),
        "before\n"
    );
}

#[test]
fn patch_entry_debug_emits_patch_diagnostics_to_stderr() {
    let dir = prepare_workspace();
    fs::write(
        dir.join("sw-runbook.yaml"),
        r#"entries:
  - type: Patch
    debug: true
    path: ./demo.txt
    patch: |
      @@ -1 +1 @@
      -before
      +after
"#,
    )
    .expect("failed to write runbook");
    write_text_file(&dir, "demo.txt", "before\n");

    let output = run_in_dir(&["run", "--input-file", "sw-runbook.yaml"], &dir);

    assert!(output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("[debug] Patch entry:"));
    assert!(stderr.contains("[debug] Patch target path:"));
    assert!(stderr.contains("demo.txt"));
    assert!(stderr.contains("[debug] Patch working directory:"));
    assert!(stderr.contains("[debug] Normalized patch text:"));
    assert!(stderr.contains("--- ./demo.txt"));
    assert!(stderr.contains("+++ ./demo.txt"));
    assert!(stderr.contains("@@ -1 +1 @@"));
    assert!(stderr.contains("[debug] Patch command stdout:"));
    assert!(stderr.contains("[debug] Patch command stderr:"));
    let readme = fs::read_to_string(dir.join("README.md")).expect("missing readme");
    assert!(readme.contains("```diff\n@@ -1 +1 @@\n-before\n+after\n```"));
    assert_eq!(
        fs::read_to_string(dir.join("demo.txt")).expect("missing restored file"),
        "before\n"
    );
}

#[test]
fn global_debug_emits_patch_diagnostics_without_patch_debug_field() {
    let dir = prepare_workspace();
    write_runbook(&dir, "sw-runbook-run-patch-success.json", "sw-runbook.json");
    write_text_file(&dir, "demo.txt", "before\n");

    let output = run_in_dir(&["run", "--debug"], &dir);

    assert!(output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("[debug] Patch entry:"));
    assert!(stderr.contains("[debug] Normalized patch text:"));
}

#[test]
fn scalar_patch_entry_applies_during_run_and_restores_after_success() {
    let dir = prepare_workspace();
    write_runbook(&dir, "sw-runbook-run-patch-scalar.yaml", "sw-runbook.yaml");
    write_text_file(&dir, "demo.txt", "before\n");

    let output = run_in_dir(&["run"], &dir);

    assert!(output.status.success());
    let readme = fs::read_to_string(dir.join("README.md")).expect("missing readme");
    assert!(readme.contains("```diff"));
    assert!(readme.contains("+after"));
    assert!(readme.contains("Patched file contents"));
    assert!(readme.contains("```\nafter\n```"));
    assert_eq!(
        fs::read_to_string(dir.join("demo.txt")).expect("missing restored file"),
        "before\n"
    );
}

#[test]
fn stacked_patch_entries_build_on_each_other_and_restore_original_file() {
    let dir = prepare_workspace();
    write_runbook(&dir, "sw-runbook-run-patch-stacked.json", "sw-runbook.json");
    write_text_file(&dir, "demo.txt", "before\n");

    let output = run_in_dir(&["run"], &dir);

    assert!(output.status.success());
    let readme = fs::read_to_string(dir.join("README.md")).expect("missing readme");
    assert!(readme.contains("Stacked patch contents"));
    assert!(readme.contains("```\nafter\n```"));
    assert_eq!(
        fs::read_to_string(dir.join("demo.txt")).expect("missing restored file"),
        "before\n"
    );
}

#[test]
fn patch_entry_restores_file_after_timeout() {
    let dir = prepare_workspace();
    write_runbook(
        &dir,
        "sw-runbook-run-patch-timeout-restore.json",
        "sw-runbook.json",
    );
    write_text_file(&dir, "demo.txt", "before\n");

    let output = run_in_dir(&["run"], &dir);

    assert_eq!(output.status.code(), Some(2));
    assert_eq!(
        fs::read_to_string(dir.join("demo.txt")).expect("missing restored file"),
        "before\n"
    );
}

#[test]
fn patch_entry_failure_is_non_interactive_and_leaves_no_sidecar_files() {
    let dir = prepare_workspace();
    write_runbook(
        &dir,
        "sw-runbook-run-patch-apply-failure.json",
        "sw-runbook.json",
    );
    write_text_file(&dir, "demo.txt", "after\n");

    let output = run_in_dir(&["run"], &dir);

    assert_eq!(output.status.code(), Some(1));
    assert!(!dir.join("README.md").exists());
    assert_eq!(
        fs::read_to_string(dir.join("demo.txt")).expect("missing target file"),
        "after\n"
    );
    assert!(!dir.join("demo.txt.orig").exists());
    assert!(!dir.join("demo.txt.rej").exists());

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("Failed to apply patch for ./demo.txt:"));
}

#[test]
fn multiline_command_lines_share_the_same_shell_context() {
    let dir = prepare_workspace();
    write_runbook(&dir, "sw-runbook-run-multiline.json", "sw-runbook.json");

    let output = run_in_dir(&["run"], &dir);

    assert!(output.status.success());
    let readme = fs::read_to_string(dir.join("README.md")).expect("missing readme output");
    assert!(readme.contains("NAME='Albert Attard'\necho ${NAME}"));
    assert!(readme.contains("Name output"));
    assert!(readme.contains("```\nAlbert Attard\n```"));
}

#[test]
fn scalar_command_scripts_share_the_same_shell_context() {
    let dir = prepare_workspace();
    write_runbook(&dir, "sw-runbook-scalar-command.yaml", "example.yaml");

    let output = run_in_dir(&["run", "--input-file", "example.yaml"], &dir);

    assert!(output.status.success());
    let readme = fs::read_to_string(dir.join("README.md")).expect("missing readme output");
    assert!(readme.contains("NAME='Albert Attard'\nprintf '%s\\n' \"${NAME}\""));
    assert!(readme.contains("Name output"));
    assert!(readme.contains("```\nAlbert Attard\n```"));
    assert_eq!(
        fs::read_to_string(dir.join("prereq-order.txt")).expect("missing prereq-order.txt"),
        "prereq\n"
    );
}

#[test]
fn prerequisites_render_and_execute_before_main_workflow() {
    let dir = prepare_workspace();
    write_runbook(
        &dir,
        "sw-runbook-run-prerequisites-success.json",
        "sw-runbook.json",
    );

    let output = run_in_dir(&["run"], &dir);

    assert!(output.status.success());
    let readme = fs::read_to_string(dir.join("README.md")).expect("missing readme output");
    assert!(readme.contains("## Prerequisites"));
    assert!(readme.contains("- Environment marker file"));
    assert!(readme.contains("Must be available before the main workflow runs."));
    assert_eq!(
        fs::read_to_string(dir.join("prereq-order.txt")).expect("missing prereq-order.txt"),
        "prereq\nmain\n"
    );
}

#[test]
fn failing_prerequisite_stops_before_main_workflow_and_reports_help() {
    let dir = prepare_workspace();
    write_runbook(
        &dir,
        "sw-runbook-run-prerequisites-failure.json",
        "sw-runbook.json",
    );

    let output = run_in_dir(&["run"], &dir);

    assert_eq!(output.status.code(), Some(2));
    assert!(!dir.join("README.md").exists());
    assert_eq!(
        fs::read_to_string(dir.join("prereq-failure-order.txt"))
            .expect("missing prereq-failure-order.txt"),
        "prereq\n"
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("Prerequisite failed: Docker daemon"));
    assert!(stderr.contains("Start Docker Desktop before running this example."));
    assert!(stderr.contains("Run: sw run --start-at 1 to resume from this entry"));
}

#[test]
fn java_prerequisites_can_pass_before_main_workflow_runs() {
    let dir = prepare_workspace();
    let java_17_home = create_fake_java_home(&dir, "jdk-17", "17");
    let java_24_home = create_fake_java_home(&dir, "jdk-24", "24");
    write_runbook(
        &dir,
        "sw-runbook-run-prerequisites-java-success.json",
        "sw-runbook.json",
    );

    let output = run_in_dir_with_env(
        &["run"],
        &dir,
        &[
            ("JAVA_17_HOME", &java_17_home),
            ("JAVA_24_HOME", &java_24_home),
        ],
    );

    assert!(output.status.success());
    assert_eq!(
        fs::read_to_string(dir.join("prereq-java-order.txt")).expect("missing prereq-java-order"),
        "main\n"
    );
}

#[test]
fn java_epp_prerequisite_can_pass_before_main_workflow_runs() {
    let dir = prepare_workspace();
    let java_epp_home = create_fake_java_home_with_version_output(
        &dir,
        "jdk-epp",
        "java version \"1.8.0_491\"\nJava(TM) SE Runtime Environment (build 1.8.0_491-perf-37-b08)\nJava HotSpot(TM) 64-Bit Server VM (build 17.0.19+8-perf-37, mixed mode, sharing)",
    );
    fs::write(
        dir.join("sw-runbook.yaml"),
        r#"entries:
  - type: Prerequisite
    checks:
      - kind: java
        name: Java EPP
        version: '8'
        distribution: epp
        java_home_env: JAVA_EPP_HOME
        contents: |
          - Java EPP must be available through `JAVA_EPP_HOME`.
        help: Set `JAVA_EPP_HOME` to a Java EPP home directory.
  - type: Command
    commands: |
      printf '%s\n' main >> epp-order.txt
"#,
    )
    .expect("failed to write runbook");

    let output = run_in_dir_with_env(&["run"], &dir, &[("JAVA_EPP_HOME", &java_epp_home)]);

    assert!(output.status.success());
    assert_eq!(
        fs::read_to_string(dir.join("epp-order.txt")).expect("missing epp-order"),
        "main\n"
    );
}

#[test]
fn command_indent_applies_to_shell_caption_and_output() {
    let dir = prepare_workspace();
    write_runbook(&dir, "sw-runbook-run-indent.json", "sw-runbook.json");

    let output = run_in_dir(&["run"], &dir);

    assert!(output.status.success());
    let readme = fs::read_to_string(dir.join("README.md")).expect("missing readme output");
    assert!(readme.contains("2. Build the application"));
    assert!(readme.contains("   ```shell\n   printf 'build ok\\n'\n   ```"));
    assert!(readme.contains("\n\n   Build output\n\n"));
    assert!(readme.contains("   ```\n   build ok\n   ```"));
}

#[test]
fn command_block_uses_tilde_fence_when_command_contains_backtick_fence() {
    let dir = prepare_workspace();
    fs::write(
        dir.join("example.yaml"),
        r#"entries:
  - type: Command
    commands: |
      cat <<'EOF' > 'Example.md'
      ```markdown
      Some markdown code
      ```

      EOF
    indent: 3
"#,
    )
    .expect("failed to write runbook");

    let output = run_in_dir(&["run", "--input-file", "example.yaml"], &dir);

    assert!(output.status.success());
    let readme = fs::read_to_string(dir.join("README.md")).expect("missing readme output");
    assert!(readme.contains(
        "   ~~~shell\n   cat <<'EOF' > 'Example.md'\n   ```markdown\n   Some markdown code\n   ```\n\n   EOF\n   ~~~"
    ));
    assert!(!readme.contains("   ```shell\n   cat <<'EOF' > 'Example.md'"));
}

#[test]
fn markdown_indent_prefixes_each_non_empty_rendered_line() {
    let dir = prepare_workspace();
    write_runbook(
        &dir,
        "sw-runbook-run-markdown-indent.json",
        "sw-runbook.json",
    );

    let output = run_in_dir(&["run"], &dir);

    assert!(output.status.success());
    let readme = fs::read_to_string(dir.join("README.md")).expect("missing readme output");
    assert!(readme.contains("   (*Optional*) List the application and the dependencies"));
    assert!(readme.contains(
        "   (*Optional*) List the application and the dependencies\n\n   Include transitive dependencies when relevant."
    ));
}

#[test]
fn output_trailing_whitespace_is_trimmed_by_default() {
    let dir = prepare_workspace();
    write_runbook(
        &dir,
        "sw-runbook-run-output-trim-default.json",
        "sw-runbook.json",
    );

    let output = run_in_dir(&["run"], &dir);

    assert!(output.status.success());
    let readme = fs::read_to_string(dir.join("README.md")).expect("missing readme output");
    assert!(readme.contains("```\n  left\n\nright\n```"));
}

#[test]
fn output_trailing_whitespace_can_be_preserved() {
    let dir = prepare_workspace();
    write_runbook(
        &dir,
        "sw-runbook-run-output-trim-disabled.json",
        "sw-runbook.json",
    );

    let output = run_in_dir(&["run"], &dir);

    assert!(output.status.success());
    let readme = fs::read_to_string(dir.join("README.md")).expect("missing readme output");
    assert!(readme.contains("```\n  left  \n   \nright   \n```"));
}

#[test]
fn invalid_runbook_returns_validation_failure_without_output_file() {
    let dir = prepare_workspace();
    write_runbook(
        &dir,
        "sw-runbook-invalid-prerequisite-help.json",
        "sw-runbook.json",
    );

    let output = run_in_dir(&["run"], &dir);

    assert_eq!(output.status.code(), Some(2));
    assert!(!dir.join("README.md").exists());

    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("Runbook is invalid"));
    assert!(stdout.contains(
        "Prerequisite check help must be a single string, not an array. Remove the surrounding [ ]."
    ));
    assert!(stdout.contains("Offending block:"));
    assert!(stdout.contains("\"name\": \"jq\""));
    assert!(stdout.contains("\"help\": ["));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(!stderr.contains("to resume from this entry"));
}

#[test]
fn missing_input_file_returns_operational_error() {
    let dir = prepare_workspace();

    let output = run_in_dir(&["run"], &dir);

    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("Failed to read"));
}

#[test]
fn command_failure_returns_exit_code_two_without_output_file() {
    let dir = prepare_workspace();
    write_runbook(&dir, "sw-runbook-run-failure.json", "sw-runbook.json");

    let output = run_in_dir(&["run"], &dir);

    assert_eq!(output.status.code(), Some(2));
    assert!(!dir.join("README.md").exists());
    assert_eq!(
        fs::read_to_string(dir.join("failure-sequence.txt"))
            .expect("missing side-effect from first command"),
        "before failure\n"
    );

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("Command failed assertion for entry:"));
    assert!(stderr.contains("\"commands\": ["));
    assert!(stderr.contains("\"false\""));
    assert!(stderr.contains("stdout:\n(empty)"));
    assert!(stderr.contains("stderr:\n(empty)"));
    assert!(stderr.contains("expected exit code 0, got 1"));
}

#[test]
fn command_failure_reports_captured_stdout_and_stderr() {
    let dir = prepare_workspace();
    write_runbook(
        &dir,
        "sw-runbook-run-failure-with-output.json",
        "sw-runbook.json",
    );

    let output = run_in_dir(&["run"], &dir);

    assert_eq!(output.status.code(), Some(2));
    assert!(!dir.join("README.md").exists());

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("stdout:\nfrom stdout\n"));
    assert!(stderr.contains("stderr:\nfrom stderr\n"));
    assert!(stderr.contains("expected exit code 0, got 1: from stderr"));
}

#[test]
fn asserted_exit_code_allows_non_zero_command_and_run_continues() {
    let dir = prepare_workspace();
    write_runbook(
        &dir,
        "sw-runbook-run-assert-exit-success.json",
        "sw-runbook.json",
    );

    let output = run_in_dir(&["run"], &dir);

    assert!(output.status.success());
    assert_eq!(
        fs::read_to_string(dir.join("assert-sequence.txt")).expect("missing follow-up effect"),
        "after assert\n"
    );

    let readme = fs::read_to_string(dir.join("README.md")).expect("missing readme output");
    assert!(readme.contains("Assertion passed"));
    assert!(readme.contains("```\nexpected output\n```"));
}

#[test]
fn asserted_exit_code_mismatch_fails_without_partial_output() {
    let dir = prepare_workspace();
    write_runbook(
        &dir,
        "sw-runbook-run-assert-exit-failure.json",
        "sw-runbook.json",
    );

    let output = run_in_dir(&["run"], &dir);

    assert_eq!(output.status.code(), Some(2));
    assert!(!dir.join("README.md").exists());
    assert_eq!(
        fs::read_to_string(dir.join("assert-mismatch.txt")).expect("missing side effect"),
        "before mismatch\n"
    );

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("Command failed assertion for entry:"));
    assert!(stderr.contains("\"commands\": ["));
    assert!(stderr.contains("\"false\""));
    assert!(stderr.contains("stdout:\n(empty)"));
    assert!(stderr.contains("stderr:\n(empty)"));
    assert!(stderr.contains("expected exit code 0, got 1"));
}

#[test]
fn stdout_contains_assertion_allows_run_to_continue() {
    let dir = prepare_workspace();
    write_runbook(
        &dir,
        "sw-runbook-run-stdout-contains-success.json",
        "sw-runbook.json",
    );

    let output = run_in_dir(&["run"], &dir);

    assert!(output.status.success());
    let readme = fs::read_to_string(dir.join("README.md")).expect("missing readme output");
    assert!(readme.contains("Captured output"));
    assert!(readme.contains("```\nAlbert Attard\nHello there\n```"));
}

#[test]
fn multiple_stdout_contains_assertions_must_all_pass() {
    let dir = prepare_workspace();
    write_runbook(
        &dir,
        "sw-runbook-run-stdout-contains-multiple.json",
        "sw-runbook.json",
    );

    let output = run_in_dir(&["run"], &dir);

    assert!(output.status.success());
    let readme = fs::read_to_string(dir.join("README.md")).expect("missing readme output");
    assert!(readme.contains("# Multiple stdout checks"));
}

#[test]
fn stdout_contains_assertion_failure_stops_the_run_without_partial_output() {
    let dir = prepare_workspace();
    write_runbook(
        &dir,
        "sw-runbook-run-stdout-contains-failure.json",
        "sw-runbook.json",
    );

    let output = run_in_dir(&["run"], &dir);

    assert_eq!(output.status.code(), Some(2));
    assert!(!dir.join("README.md").exists());
    assert!(!dir.join("contains-failure.txt").exists());

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("Command failed assertion for entry:"));
    assert!(stderr.contains("\"commands\": ["));
    assert!(stderr.contains("\"printf 'actual output\\\\n'\""));
    assert!(stderr.contains("stdout:\nactual output\n"));
    assert!(stderr.contains("stderr:\n(empty)"));
    assert!(stderr.contains("stdout did not contain `expected output`"));
}

#[test]
fn file_exists_assertion_allows_run_to_continue() {
    let dir = prepare_workspace();
    write_runbook(
        &dir,
        "sw-runbook-run-assert-file-exists-success.json",
        "sw-runbook.json",
    );

    let output = run_in_dir(&["run"], &dir);

    assert!(output.status.success());
    assert!(dir.join("artifact.txt").exists());
}

#[test]
fn file_exists_assertion_failure_stops_the_run_without_partial_output() {
    let dir = prepare_workspace();
    write_runbook(
        &dir,
        "sw-runbook-run-assert-file-exists-failure.json",
        "sw-runbook.json",
    );

    let output = run_in_dir(&["run"], &dir);

    assert_eq!(output.status.code(), Some(2));
    assert!(!dir.join("README.md").exists());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("file `./artifact.txt` did not exist"));
}

#[test]
fn file_sha256_assertion_allows_run_to_continue() {
    let dir = prepare_workspace();
    write_runbook(
        &dir,
        "sw-runbook-run-assert-file-sha256-success.json",
        "sw-runbook.json",
    );

    let output = run_in_dir(&["run"], &dir);

    assert!(output.status.success());
    assert!(dir.join("artifact.txt").exists());
}

#[test]
fn file_sha256_assertion_failure_stops_the_run_without_partial_output() {
    let dir = prepare_workspace();
    write_runbook(
        &dir,
        "sw-runbook-run-assert-file-sha256-failure.json",
        "sw-runbook.json",
    );

    let output = run_in_dir(&["run"], &dir);

    assert_eq!(output.status.code(), Some(2));
    assert!(!dir.join("README.md").exists());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("file `./artifact.txt` had sha256 `5b3513f580c8397212ff2c8f459c199efc0c90e4354a5f3533adf0a3fff3a530` instead of `aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa`"));
}

#[test]
fn failed_command_prints_resume_hint_for_failed_entry() {
    let dir = prepare_workspace();
    fs::write(
        dir.join("sw-runbook.yaml"),
        r#"entries:
  - type: Heading
    level: H1
    title: Resume hint

  - type: Command
    commands: |
      exit 1
"#,
    )
    .expect("failed to write runbook");

    let output = run_in_dir(&["run"], &dir);

    assert_eq!(output.status.code(), Some(2));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("Run: sw run --start-at 2 to resume from this entry"));
}

#[test]
fn failed_command_resume_hint_preserves_debugging_flags() {
    let dir = prepare_workspace();
    fs::write(
        dir.join("sw-runbook.yaml"),
        r#"entries:
  - type: Heading
    level: H1
    title: Resume hint

  - type: Command
    commands: |
      exit 1
    cleanup: |
      printf 'cleanup\n' > cleanup.txt
"#,
    )
    .expect("failed to write runbook");

    let output = run_in_dir(&["run", "--verbose", "--preserve-on-failure"], &dir);

    assert_eq!(output.status.code(), Some(2));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains(
        "Run: sw run --verbose --preserve-on-failure --start-at 2 to resume from this entry"
    ));
}

#[test]
fn failed_command_resume_hint_preserves_run_options() {
    let dir = prepare_workspace();
    fs::create_dir_all(dir.join("workspace")).expect("failed to create workspace");
    fs::write(
        dir.join("custom runbook.yaml"),
        r#"entries:
  - type: Command
    commands: |
      exit 1
"#,
    )
    .expect("failed to write runbook");

    let output = run_in_dir(
        &[
            "run",
            "--input-file",
            "custom runbook.yaml",
            "--input-format=yaml",
            "--working-directory",
            "workspace",
            "--output-file",
            "custom output.md",
        ],
        &dir,
    );

    assert_eq!(output.status.code(), Some(2));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains(
        "Run: sw run --input-file 'custom runbook.yaml' --input-format=yaml --working-directory workspace --output-file 'custom output.md' --start-at 1 to resume from this entry"
    ));
}

#[test]
fn command_with_timeout_completing_in_time_succeeds() {
    let dir = prepare_workspace();
    write_runbook(
        &dir,
        "sw-runbook-run-timeout-success.json",
        "sw-runbook.json",
    );

    let output = run_in_dir(&["run"], &dir);

    assert!(output.status.success());
    let readme = fs::read_to_string(dir.join("README.md")).expect("missing readme output");
    assert!(readme.contains("Timeout success output"));
    assert!(readme.contains("```\ncompleted quickly\n```"));
}

#[test]
fn timed_out_command_is_terminated_and_preserves_partial_output() {
    let dir = prepare_workspace();
    write_runbook(
        &dir,
        "sw-runbook-run-timeout-failure.json",
        "sw-runbook.json",
    );

    let output = run_in_dir(&["run"], &dir);

    assert_eq!(output.status.code(), Some(2));
    assert!(!dir.join("timeout-after.txt").exists());
    let readme = fs::read_to_string(dir.join("README.md")).expect("missing readme output");
    assert!(readme.contains("# Timeout failure"));
    assert!(readme.contains("Timed out output"));
    assert!(readme.contains("```\nbefore timeout\n```"));

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("Command timed out after 1 second"));
    assert!(stderr.contains("Run: sw run --start-at 2 to resume from this entry"));
}

#[test]
fn timeout_still_applies_while_background_process_holds_command_pipes_open() {
    let dir = prepare_workspace();
    fs::write(
        dir.join("sw-runbook.yaml"),
        r#"entries:
  - type: Heading
    level: H1
    title: Timeout lifecycle

  - type: Command
    timeout: 1 second
    commands: |
      sleep 999 &
      echo "$!" > sleeper.pid
      printf 'started\n'
    cleanup: |
      if [ -f sleeper.pid ]; then
        kill "$(cat sleeper.pid)" 2>/dev/null || true
      fi
    output:
      caption: Repro output
"#,
    )
    .expect("failed to write runbook");

    let output = run_in_dir_with_process_timeout(
        &["run", "--input-file", "sw-runbook.yaml"],
        &dir,
        Duration::from_secs(8),
    );

    assert_eq!(output.status.code(), Some(2));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("Command timed out after 1 second"));
    assert!(stderr.contains(
        "Run: sw run --input-file sw-runbook.yaml --start-at 2 to resume from this entry"
    ));

    let readme = fs::read_to_string(dir.join("README.md")).expect("missing readme output");
    assert!(readme.contains("# Timeout lifecycle"));
    assert!(readme.contains("Repro output"));
    assert!(readme.contains("```\nstarted\n```"));
}

#[test]
fn cleanup_runs_in_reverse_order_after_successful_run() {
    let dir = prepare_workspace();
    write_runbook(
        &dir,
        "sw-runbook-run-cleanup-success.json",
        "sw-runbook.json",
    );

    let output = run_in_dir(&["run"], &dir);

    assert!(output.status.success());
    assert_eq!(
        fs::read_to_string(dir.join("cleanup-order.txt")).expect("missing cleanup order file"),
        "A main\nB main\nB cleanup\nA cleanup\n"
    );
}

#[test]
fn cleanup_runs_after_command_failure() {
    let dir = prepare_workspace();
    write_runbook(
        &dir,
        "sw-runbook-run-cleanup-on-failure.json",
        "sw-runbook.json",
    );

    let output = run_in_dir(&["run"], &dir);

    assert_eq!(output.status.code(), Some(2));
    assert!(!dir.join("README.md").exists());
    assert_eq!(
        fs::read_to_string(dir.join("cleanup-on-failure.txt"))
            .expect("missing cleanup-on-failure file"),
        "before failure\ncleanup after failure\n"
    );
}

#[test]
fn preserve_on_failure_skips_cleanup_after_command_failure() {
    let dir = prepare_workspace();
    write_runbook(
        &dir,
        "sw-runbook-run-cleanup-on-failure.json",
        "sw-runbook.json",
    );

    let output = run_in_dir(&["run", "--preserve-on-failure"], &dir);

    assert_eq!(output.status.code(), Some(2));
    assert_eq!(
        fs::read_to_string(dir.join("cleanup-on-failure.txt"))
            .expect("missing cleanup-on-failure file"),
        "before failure\n"
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains(
        "Preserved run state after failure; skipped 1 cleanup block and 0 patch restores."
    ));
    assert!(
        stderr.contains("Run: sw run --preserve-on-failure --start-at 2 to resume from this entry")
    );
}

#[test]
fn preserve_on_failure_before_subcommand_uses_default_run_behavior() {
    let dir = prepare_workspace();
    write_runbook(
        &dir,
        "sw-runbook-run-cleanup-on-failure.json",
        "sw-runbook.json",
    );

    let output = run_in_dir(&["--preserve-on-failure"], &dir);

    assert_eq!(output.status.code(), Some(2));
    assert_eq!(
        fs::read_to_string(dir.join("cleanup-on-failure.txt"))
            .expect("missing cleanup-on-failure file"),
        "before failure\n"
    );
}

#[test]
fn preserve_on_failure_still_runs_cleanup_after_success() {
    let dir = prepare_workspace();
    write_runbook(
        &dir,
        "sw-runbook-run-cleanup-success.json",
        "sw-runbook.json",
    );

    let output = run_in_dir(&["run", "--preserve-on-failure"], &dir);

    assert!(output.status.success());
    assert_eq!(
        fs::read_to_string(dir.join("cleanup-order.txt")).expect("missing cleanup order file"),
        "A main\nB main\nB cleanup\nA cleanup\n"
    );
}

#[test]
fn preserve_on_failure_skips_patch_restore_after_failure() {
    let dir = prepare_workspace();
    fs::write(dir.join("demo.txt"), "before\n").expect("failed to write demo");
    fs::write(
        dir.join("sw-runbook.yaml"),
        r#"entries:
  - type: Patch
    path: ./demo.txt
    patch: |
      @@ -1 +1 @@
      -before
      +after

  - type: Command
    commands: |
      exit 1
"#,
    )
    .expect("failed to write runbook");

    let output = run_in_dir(&["run", "--preserve-on-failure"], &dir);

    assert_eq!(output.status.code(), Some(2));
    assert_eq!(
        fs::read_to_string(dir.join("demo.txt")).expect("missing demo"),
        "after\n"
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains(
        "Preserved run state after failure; skipped 0 cleanup blocks and 1 patch restore."
    ));
}

#[test]
fn cleanup_runs_after_timeout() {
    let dir = prepare_workspace();
    write_runbook(
        &dir,
        "sw-runbook-run-cleanup-on-timeout.json",
        "sw-runbook.json",
    );

    let output = run_in_dir(&["run"], &dir);

    assert_eq!(output.status.code(), Some(2));
    assert_eq!(
        fs::read_to_string(dir.join("cleanup-on-timeout.txt"))
            .expect("missing cleanup-on-timeout file"),
        "before timeout\ncleanup after timeout\n"
    );
}

#[test]
fn cleanup_supports_multiline_control_structures() {
    let dir = prepare_workspace();
    write_runbook(
        &dir,
        "sw-runbook-run-cleanup-multiline-control-structure.json",
        "sw-runbook.json",
    );

    let output = run_in_dir(&["run"], &dir);

    assert!(output.status.success());
    assert_eq!(
        fs::read_to_string(dir.join("cleanup-multiline.txt"))
            .expect("missing cleanup multiline file"),
        "main\ncleanup context\n"
    );
}

#[test]
fn cleanup_accepts_scalar_script_in_yaml() {
    let dir = prepare_workspace();
    write_runbook(&dir, "sw-runbook-scalar-cleanup.yaml", "sw-runbook.yaml");

    let output = run_in_dir(&["run", "--input-file", "sw-runbook.yaml"], &dir);

    assert!(output.status.success());
    assert_eq!(
        fs::read_to_string(dir.join("cleanup-scalar.txt")).expect("missing cleanup scalar file"),
        "main\ncleanup context\n"
    );
}

#[test]
fn cleanup_preserves_shell_line_continuations() {
    let dir = prepare_workspace();
    fs::write(
        dir.join("sw-runbook.yaml"),
        r#"entries:
  - type: Command
    commands: |
      printf 'main\n' > main.txt
    cleanup: |
      printf '%s\n' \
        cleanup \
        > cleanup-continuation.txt
"#,
    )
    .expect("failed to write runbook");

    let output = run_in_dir(&["run", "--input-file", "sw-runbook.yaml"], &dir);

    assert!(output.status.success());
    assert_eq!(
        fs::read_to_string(dir.join("main.txt")).expect("missing main.txt"),
        "main\n"
    );
    assert_eq!(
        fs::read_to_string(dir.join("cleanup-continuation.txt"))
            .expect("missing cleanup continuation file"),
        "cleanup\n"
    );
}

#[test]
fn command_working_dir_applies_to_commands_cleanup_and_file_assertions() {
    let dir = prepare_workspace();
    write_runbook(&dir, "sw-runbook-working-dir.yaml", "sw-runbook.yaml");
    fs::create_dir_all(dir.join("reverse-proxy")).expect("failed to create working directory");

    let output = run_in_dir(&["run", "--input-file", "sw-runbook.yaml"], &dir);

    assert!(output.status.success());
    assert_eq!(
        fs::read_to_string(dir.join("reverse-proxy/main.txt")).expect("missing main.txt"),
        "main\ncleanup\n"
    );
    assert_eq!(
        fs::read_to_string(dir.join("reverse-proxy/assert.txt")).expect("missing assert.txt"),
        "assert\n"
    );
}

#[test]
fn command_working_dir_renders_as_copyable_subshell_wrapper() {
    let dir = prepare_workspace();
    write_runbook(&dir, "sw-runbook-working-dir.yaml", "sw-runbook.yaml");
    fs::create_dir_all(dir.join("reverse-proxy")).expect("failed to create working directory");

    let output = run_in_dir(&["run", "--input-file", "sw-runbook.yaml"], &dir);

    assert!(output.status.success());
    let readme = fs::read_to_string(dir.join("README.md")).expect("missing readme output");
    assert!(
        readme.contains("```shell\n(\n  cd 'reverse-proxy' &&\n  printf 'main\\n' > main.txt\n)")
    );
    assert!(
        readme
            .contains("```shell\n(\n  cd 'reverse-proxy' &&\n  printf 'assert\\n' > assert.txt\n)")
    );
}

#[test]
fn command_without_working_dir_keeps_existing_rendered_shape() {
    let dir = prepare_workspace();
    write_runbook(&dir, "sw-runbook-run-success.json", "sw-runbook.json");

    let output = run_in_dir(&["run"], &dir);

    assert!(output.status.success());
    let readme = fs::read_to_string(dir.join("README.md")).expect("missing readme output");
    assert!(readme.contains("```shell\nprintf 'Hello there\\n'\n```"));
    assert!(!readme.contains("\n(\n  cd "));
}

#[test]
fn command_working_dir_renders_shell_safe_quotes() {
    let dir = prepare_workspace();
    fs::create_dir_all(dir.join("dir'with-quote"))
        .expect("failed to create quoted working directory");
    fs::write(
        dir.join("sw-runbook.yaml"),
        r#"entries:
  - type: Command
    working_directory: dir'with-quote
    commands: |
      printf 'quoted\n' > output.txt
"#,
    )
    .expect("failed to write runbook");

    let output = run_in_dir(&["run", "--input-file", "sw-runbook.yaml"], &dir);

    assert!(output.status.success());
    let readme = fs::read_to_string(dir.join("README.md")).expect("missing readme output");
    assert!(readme.contains("cd 'dir'\"'\"'with-quote' &&"));
}

#[test]
fn cleanup_failures_do_not_stop_remaining_cleanup_and_fail_the_run() {
    let dir = prepare_workspace();
    write_runbook(
        &dir,
        "sw-runbook-run-cleanup-failure.json",
        "sw-runbook.json",
    );

    let output = run_in_dir(&["run"], &dir);

    assert_eq!(output.status.code(), Some(2));
    let readme = fs::read_to_string(dir.join("README.md")).expect("missing readme output");
    assert!(readme.contains("```shell"));
    assert_eq!(
        fs::read_to_string(dir.join("cleanup-failure-order.txt"))
            .expect("missing cleanup failure order file"),
        "A main\nB main\nB cleanup\nA cleanup 1\nA cleanup 2\n"
    );

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("Cleanup failed"));
    assert!(stderr.contains("Cleanup failed for command entry"));
    assert!(stderr.contains("\"type\": \"Command\""));
    assert!(stderr.contains("cleanup working directory:"));
    assert!(stderr.contains("cleanup script:"));
    assert!(stderr.contains("printf 'A cleanup 1\\n' >> cleanup-failure-order.txt"));
    assert!(stderr.contains("cleanup stdout:"));
    assert!(stderr.contains("cleanup stderr:"));
    assert!(stderr.contains("Cleanup failed with exit code 1"));
}

#[test]
fn command_scoped_debug_prints_cleanup_diagnostics() {
    let dir = prepare_workspace();
    fs::write(
        dir.join("sw-runbook.yaml"),
        r#"entries:
  - type: Command
    debug: true
    commands: |
      printf 'main\n'
    cleanup: |
      printf 'cleanup stdout\n'
      printf 'cleanup stderr\n' >&2
"#,
    )
    .expect("failed to write runbook");

    let output = run_in_dir(&["run", "--input-file", "sw-runbook.yaml"], &dir);

    assert!(output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("[debug] Cleanup command entry:"));
    assert!(stderr.contains("[debug] Cleanup working directory:"));
    assert!(stderr.contains("[debug] Cleanup script:"));
    assert!(stderr.contains("printf 'cleanup stdout\\n'"));
    assert!(stderr.contains("[debug] Cleanup stdout:"));
    assert!(stderr.contains("cleanup stdout"));
    assert!(stderr.contains("[debug] Cleanup stderr:"));
    assert!(stderr.contains("cleanup stderr"));
}

#[test]
fn global_debug_prints_cleanup_diagnostics() {
    let dir = prepare_workspace();
    fs::write(
        dir.join("sw-runbook.yaml"),
        r#"entries:
  - type: Command
    commands: |
      printf 'main\n'
    cleanup: |
      printf 'cleanup stdout\n'
"#,
    )
    .expect("failed to write runbook");

    let output = run_in_dir(&["run", "--debug", "--input-file", "sw-runbook.yaml"], &dir);

    assert!(output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("[debug] Cleanup command entry:"));
    assert!(stderr.contains("[debug] Cleanup working directory:"));
    assert!(stderr.contains("[debug] Cleanup script:"));
    assert!(stderr.contains("[debug] Cleanup stdout:"));
    assert!(stderr.contains("cleanup stdout"));
}

#[test]
fn command_without_cleanup_automatically_terminates_started_processes_after_success() {
    let dir = prepare_workspace();
    write_runbook(
        &dir,
        "sw-runbook-run-auto-process-cleanup-success.json",
        "sw-runbook.json",
    );

    let output = run_in_dir(&["run"], &dir);

    assert!(output.status.success());
    assert_eq!(
        fs::read_to_string(dir.join("auto-cleanup-success-state.txt"))
            .expect("missing auto cleanup success state"),
        "dead\n"
    );
}

#[test]
fn command_without_cleanup_automatically_terminates_started_processes_after_failure() {
    let dir = prepare_workspace();
    write_runbook(
        &dir,
        "sw-runbook-run-auto-process-cleanup-failure.json",
        "sw-runbook.json",
    );

    let output = run_in_dir(&["run"], &dir);

    assert_eq!(output.status.code(), Some(2));
    let pid = fs::read_to_string(dir.join("auto-cleanup-failure.pid"))
        .expect("missing auto cleanup failure pid")
        .trim()
        .to_string();
    assert!(!process_is_running(&dir, &pid));
}

#[test]
fn command_without_cleanup_automatically_terminates_started_processes_after_timeout() {
    let dir = prepare_workspace();
    write_runbook(
        &dir,
        "sw-runbook-run-auto-process-cleanup-timeout.json",
        "sw-runbook.json",
    );

    let output = run_in_dir(&["run"], &dir);

    assert_eq!(output.status.code(), Some(2));
    let pid = fs::read_to_string(dir.join("auto-cleanup-timeout.pid"))
        .expect("missing auto cleanup timeout pid")
        .trim()
        .to_string();
    assert!(!process_is_running(&dir, &pid));
}

#[test]
fn automatic_cleanup_treats_missing_process_group_as_noop() {
    let dir = prepare_workspace();
    write_runbook(
        &dir,
        "sw-runbook-run-auto-process-cleanup-missing-process-noop.json",
        "sw-runbook.json",
    );

    let output = run_in_dir(&["run"], &dir);

    assert!(output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(!stderr.contains("No such process"));
    let readme = fs::read_to_string(dir.join("README.md")).expect("missing readme output");
    assert!(readme.contains("Command output"));
    assert!(readme.contains("done"));
}

#[test]
fn command_with_cleanup_uses_manual_cleanup_instead_of_automatic_process_cleanup() {
    let dir = prepare_workspace();
    write_runbook(
        &dir,
        "sw-runbook-run-manual-cleanup-overrides-auto.json",
        "sw-runbook.json",
    );

    let output = run_in_dir(&["run"], &dir);

    assert!(output.status.success());
    assert_eq!(
        fs::read_to_string(dir.join("manual-cleanup-state.txt"))
            .expect("missing manual cleanup state"),
        "alive\n"
    );
    assert_eq!(
        fs::read_to_string(dir.join("manual-cleanup-log.txt")).expect("missing manual cleanup log"),
        "manual cleanup\n"
    );
    let pid = fs::read_to_string(dir.join("manual-cleanup.pid"))
        .expect("missing manual cleanup pid")
        .trim()
        .to_string();
    let probe = std::process::Command::new("sh")
        .arg("-lc")
        .arg(format!("kill -0 \"{pid}\" 2>/dev/null"))
        .current_dir(&dir)
        .status()
        .expect("failed to probe manual cleanup pid");
    assert!(!probe.success());
}

#[test]
fn json_output_content_type_uses_json_fenced_block() {
    let dir = prepare_workspace();
    write_runbook(&dir, "sw-runbook-run-output-json.json", "sw-runbook.json");

    let output = run_in_dir(&["run"], &dir);

    assert!(output.status.success());
    let readme = fs::read_to_string(dir.join("README.md")).expect("missing readme output");
    assert!(readme.contains("```json\n{\"name\":\"Albert Attard\"}\n```"));
}

#[test]
fn command_output_uses_tilde_fence_when_output_contains_backtick_fence() {
    let dir = prepare_workspace();
    fs::write(
        dir.join("example.yaml"),
        r#"entries:
  - type: Command
    commands: |
      printf '%s\n' '```json' '{"status":"ok"}' '```'
    output:
      content_type: json
"#,
    )
    .expect("failed to write runbook");

    let output = run_in_dir(&["run", "--input-file", "example.yaml"], &dir);

    assert!(output.status.success());
    let readme = fs::read_to_string(dir.join("README.md")).expect("missing readme output");
    assert!(readme.contains("~~~json\n```json\n{\"status\":\"ok\"}\n```\n~~~"));
    assert!(!readme.contains("```json\n```json\n{\"status\":\"ok\"}\n```\n```"));
}

#[test]
fn java_output_content_type_uses_java_fenced_block() {
    let dir = prepare_workspace();
    write_runbook(&dir, "sw-runbook-run-output-java.json", "sw-runbook.json");

    let output = run_in_dir(&["run"], &dir);

    assert!(output.status.success());
    let readme = fs::read_to_string(dir.join("README.md")).expect("missing readme output");
    assert!(readme.contains("```java\nclass Demo {}\n```"));
}

#[test]
fn html_output_content_type_uses_html_fenced_block() {
    let dir = prepare_workspace();
    write_runbook(&dir, "sw-runbook-run-output-html.json", "sw-runbook.json");

    let output = run_in_dir(&["run"], &dir);

    assert!(output.status.success());
    let readme = fs::read_to_string(dir.join("README.md")).expect("missing readme output");
    assert!(readme.contains("```html\n<h1>Hello</h1>\n```"));
}

#[test]
fn markdown_output_content_type_uses_markdown_fenced_block() {
    let dir = prepare_workspace();
    write_runbook(
        &dir,
        "sw-runbook-run-output-markdown.json",
        "sw-runbook.json",
    );

    let output = run_in_dir(&["run"], &dir);

    assert!(output.status.success());
    let readme = fs::read_to_string(dir.join("README.md")).expect("missing readme output");
    assert!(readme.contains("```markdown\n# Generated\n\n- item\n```"));
}

#[test]
fn diff_output_content_type_uses_diff_fenced_block() {
    let dir = prepare_workspace();
    fs::write(
        dir.join("sw-runbook.yaml"),
        r#"entries:
  - type: Command
    commands: |
      printf '%s\n' '--- a/docs/tasks/TASK-004.md' '+++ b/docs/tasks/TASK-004.md' '+Ready'
    output:
      content_type: diff
"#,
    )
    .expect("failed to write runbook");

    let output = run_in_dir(&["run"], &dir);

    assert!(output.status.success());
    let readme = fs::read_to_string(dir.join("README.md")).expect("missing readme output");
    assert!(readme.contains(
        r#"```diff
--- a/docs/tasks/TASK-004.md
+++ b/docs/tasks/TASK-004.md
+Ready
```"#
    ));
}

#[test]
fn output_without_content_type_uses_text_fenced_block() {
    let dir = prepare_workspace();
    write_runbook(&dir, "sw-runbook-run-success.json", "sw-runbook.json");

    let output = run_in_dir(&["run"], &dir);

    assert!(output.status.success());
    let readme = fs::read_to_string(dir.join("README.md")).expect("missing readme output");
    assert!(readme.contains("```\nHello there\n```"));
}

#[test]
fn output_with_text_content_type_uses_unlabeled_fenced_block() {
    let dir = prepare_workspace();
    write_runbook(&dir, "sw-runbook-run-output-text.json", "sw-runbook.json");

    let output = run_in_dir(&["run"], &dir);

    assert!(output.status.success());
    let readme = fs::read_to_string(dir.join("README.md")).expect("missing readme output");
    assert!(readme.contains("```\nplain text\n```"));
}

#[test]
fn output_trim_empty_lines_leading_trailing_removes_outer_blank_lines() {
    let dir = prepare_workspace();
    write_runbook(
        &dir,
        "sw-runbook-run-output-trim-empty-lines-leading-trailing.json",
        "sw-runbook.json",
    );

    let output = run_in_dir(&["run"], &dir);

    assert!(output.status.success());
    let readme = fs::read_to_string(dir.join("README.md")).expect("missing readme output");
    assert!(readme.contains("```\nalpha\n\nbeta\n```"));
}

#[test]
fn output_trim_empty_lines_defaults_to_leading_trailing() {
    let dir = prepare_workspace();
    write_runbook(
        &dir,
        "sw-runbook-run-output-trim-empty-lines-default.json",
        "sw-runbook.json",
    );

    let output = run_in_dir(&["run"], &dir);

    assert!(output.status.success());
    let readme = fs::read_to_string(dir.join("README.md")).expect("missing readme output");
    assert!(readme.contains("```\nalpha\n\nbeta\n```"));
}

#[test]
fn output_trim_empty_lines_leading_removes_only_leading_blank_lines() {
    let dir = prepare_workspace();
    write_runbook(
        &dir,
        "sw-runbook-run-output-trim-empty-lines-leading.json",
        "sw-runbook.json",
    );

    let output = run_in_dir(&["run"], &dir);

    assert!(output.status.success());
    let readme = fs::read_to_string(dir.join("README.md")).expect("missing readme output");
    assert!(readme.contains("```\nalpha\n\nbeta\n\n\n```"));
}

#[test]
fn output_trim_empty_lines_trailing_removes_only_trailing_blank_lines() {
    let dir = prepare_workspace();
    write_runbook(
        &dir,
        "sw-runbook-run-output-trim-empty-lines-trailing.json",
        "sw-runbook.json",
    );

    let output = run_in_dir(&["run"], &dir);

    assert!(output.status.success());
    let readme = fs::read_to_string(dir.join("README.md")).expect("missing readme output");
    assert!(readme.contains("```\n\n\nalpha\n\nbeta\n```"));
}

#[test]
fn output_trim_empty_lines_none_preserves_outer_blank_lines() {
    let dir = prepare_workspace();
    write_runbook(
        &dir,
        "sw-runbook-run-output-trim-empty-lines-none.json",
        "sw-runbook.json",
    );

    let output = run_in_dir(&["run"], &dir);

    assert!(output.status.success());
    let readme = fs::read_to_string(dir.join("README.md")).expect("missing readme output");
    assert!(readme.contains("```\n\n\nalpha\n\nbeta\n\n\n```"));
}

#[test]
fn output_stream_defaults_to_combined() {
    let dir = prepare_workspace();
    write_runbook(
        &dir,
        "sw-runbook-run-output-stream-default.json",
        "sw-runbook.json",
    );

    let output = run_in_dir(&["run"], &dir);

    assert!(output.status.success());
    let readme = fs::read_to_string(dir.join("README.md")).expect("missing readme output");
    assert!(readme.contains("Stream output\n\n```\nstdout only\nstderr only\n```"));
}

#[test]
fn output_stream_stderr_renders_only_stderr() {
    let dir = prepare_workspace();
    write_runbook(
        &dir,
        "sw-runbook-run-output-stream-stderr.json",
        "sw-runbook.json",
    );

    let output = run_in_dir(&["run"], &dir);

    assert!(output.status.success());
    let readme = fs::read_to_string(dir.join("README.md")).expect("missing readme output");
    assert!(readme.contains("Stream output\n\n```\nstderr only\n```"));
    assert!(!readme.contains("Stream output\n\n```\nstdout only\n```"));
}

#[test]
fn output_stream_combined_renders_stdout_then_stderr() {
    let dir = prepare_workspace();
    write_runbook(
        &dir,
        "sw-runbook-run-output-stream-combined.json",
        "sw-runbook.json",
    );

    let output = run_in_dir(&["run"], &dir);

    assert!(output.status.success());
    let readme = fs::read_to_string(dir.join("README.md")).expect("missing readme output");
    assert!(readme.contains("```\nstdout line\nstderr line\n```"));
}

#[test]
fn output_stream_stderr_applies_rewrites_to_selected_stream() {
    let dir = prepare_workspace();
    write_runbook(
        &dir,
        "sw-runbook-run-output-stream-stderr-rewrite.json",
        "sw-runbook.json",
    );

    let output = run_in_dir(&["run"], &dir);

    assert!(output.status.success());
    let readme = fs::read_to_string(dir.join("README.md")).expect("missing readme output");
    assert!(readme.contains("Rewritten stream output\n\n```\nlevel=info\n```"));
    assert!(!readme.contains("Rewritten stream output\n\n```\nlevel=warn\n```"));
    assert!(!readme.contains("Rewritten stream output\n\n```\nstdout should stay hidden\n```"));
}

#[test]
fn output_stream_combined_applies_trimming_after_stream_selection() {
    let dir = prepare_workspace();
    write_runbook(
        &dir,
        "sw-runbook-run-output-stream-combined-trim.json",
        "sw-runbook.json",
    );

    let output = run_in_dir(&["run"], &dir);

    assert!(output.status.success());
    let readme = fs::read_to_string(dir.join("README.md")).expect("missing readme output");
    assert!(readme.contains("```\nalpha\n\nbeta\n```"));
}

#[test]
fn scalar_output_caption_does_not_add_blank_line_before_output_block() {
    let dir = prepare_workspace();
    fs::write(
        dir.join("example.yaml"),
        r#"entries:
  - type: Command
    commands:
      - printf 'line 1\nline 2\n'
    output:
      caption: |
        This command is expected to fail for the vulnerable version in this example.
        That is fine. The important point is that it also primes the local cache and
        produces the HTML report.
"#,
    )
    .expect("failed to write runbook");

    let output = run_in_dir(&["run", "--input-file", "example.yaml"], &dir);

    assert!(output.status.success());
    let readme = fs::read_to_string(dir.join("README.md")).expect("missing readme output");
    assert!(readme.contains("produces the HTML report.\n\n```\nline 1\nline 2\n```"));
    assert!(!readme.contains("produces the HTML report.\n\n\n```\nline 1\nline 2\n```"));
}

#[test]
fn output_caption_interpolates_same_command_and_earlier_captures() {
    let dir = prepare_workspace();
    fs::write(
        dir.join("example.yaml"),
        r#"entries:
  - type: Command
    commands: |
      printf 'collector=G1\n'
    capture:
      - name: collector_name
        source: stdout
        stage: raw
        pattern: 'collector=(.+)'

  - type: Command
    commands: |
      printf 'GC(42) Pause Young\n'
    output:
      caption: |
        @{collector_name} ran @{gc_count} times.
        Literal syntax: @@{gc_count}
        Digest syntax: image:tag\@@{digest}
    capture:
      - name: gc_count
        source: stdout
        stage: raw
        pattern: 'GC\((\d+)\)'
      - name: digest
        source: stdout
        stage: raw
        pattern: 'GC\((\d+)\)'
"#,
    )
    .expect("failed to write runbook");

    let output = run_in_dir(&["run", "--input-file", "example.yaml"], &dir);

    assert!(output.status.success());
    let readme = fs::read_to_string(dir.join("README.md")).expect("missing readme output");
    assert!(
        readme.contains(
            "G1 ran 42 times.\nLiteral syntax: @{gc_count}\nDigest syntax: image:tag@42\n\n```\nGC(42) Pause Young\n```"
        )
    );
}

#[test]
fn output_caption_unknown_capture_fails_run() {
    let dir = prepare_workspace();
    fs::write(
        dir.join("example.yaml"),
        r#"entries:
  - type: Command
    commands: |
      printf 'hello\n'
    output:
      caption: |
        Missing value: @{missing_capture}
"#,
    )
    .expect("failed to write runbook");

    let output = run_in_dir(&["run", "--input-file", "example.yaml"], &dir);

    assert_eq!(output.status.code(), Some(2));
    assert!(!dir.join("README.md").exists());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains(
        "Command output caption references unknown captured variable `@{missing_capture}`"
    ));
}

#[test]
fn output_stream_does_not_change_stdout_capture_or_assertions() {
    let dir = prepare_workspace();
    write_runbook(
        &dir,
        "sw-runbook-run-output-stream-capture-stdout.json",
        "sw-runbook.json",
    );

    let output = run_in_dir(&["run"], &dir);

    assert!(output.status.success());
    let readme = fs::read_to_string(dir.join("README.md")).expect("missing readme output");
    assert!(readme.contains("Rendered stderr\n\n```\nvisible stderr\n```"));
    assert!(readme.contains("Captured token\n\n```\ncaptured=stdout-value\n```"));
    assert!(!readme.contains("Rendered stderr\n\n```\ntoken=stdout-value\n```"));
}

#[test]
fn output_rewrite_replace_rules_apply_in_order() {
    let dir = prepare_workspace();
    write_runbook(
        &dir,
        "sw-runbook-run-output-rewrite-replace.json",
        "sw-runbook.json",
    );

    let output = run_in_dir(&["run"], &dir);

    assert!(output.status.success());
    let readme = fs::read_to_string(dir.join("README.md")).expect("missing readme output");
    assert!(readme.contains("```\nuser=demo-user path=/path/to/project\n```"));
}

#[test]
fn output_rewrite_replace_rules_can_interpolate_earlier_captures() {
    let dir = prepare_workspace();
    write_runbook(
        &dir,
        "sw-runbook-run-output-rewrite-replacement-capture.json",
        "sw-runbook.json",
    );

    let output = run_in_dir(&["run"], &dir);

    assert!(output.status.success());
    let readme = fs::read_to_string(dir.join("README.md")).expect("missing readme output");
    assert!(readme.contains("```\naudio file> @{audio_name}: demo.mp3\n```"));
}

#[test]
fn output_rewrite_patterns_can_interpolate_earlier_captures() {
    let dir = prepare_workspace();
    write_runbook(
        &dir,
        "sw-runbook-run-output-rewrite-pattern-capture.json",
        "sw-runbook.json",
    );

    let output = run_in_dir(&["run"], &dir);

    assert!(output.status.success());
    let readme = fs::read_to_string(dir.join("README.md")).expect("missing readme output");
    assert!(readme.contains("```\naudio file> @{audio_path_raw}: demo.mp3\n```"));
}

#[test]
fn rewrite_capture_as_generates_original_and_rewritten_variables() {
    let dir = prepare_workspace();
    write_runbook(
        &dir,
        "sw-runbook-run-rewrite-generated-capture-pair.json",
        "sw-runbook.json",
    );

    let output = run_in_dir(&["run"], &dir);

    assert!(output.status.success());
    assert_eq!(
        fs::read_to_string(dir.join("original-name.txt")).expect("missing original-name.txt"),
        "audio_20260312_142351\n"
    );
    assert_eq!(
        fs::read_to_string(dir.join("rewritten-name.txt")).expect("missing rewritten-name.txt"),
        "audio_20770427_123456\n"
    );
    let readme = fs::read_to_string(dir.join("README.md")).expect("missing readme output");
    assert!(readme.contains("Original: `audio_20260312_142351`"));
    assert!(readme.contains("Rewritten: `audio_20770427_123456`"));
}

#[test]
fn rewrite_capture_as_failure_reports_command_context_and_streams() {
    let dir = prepare_workspace();
    write_runbook(
        &dir,
        "sw-runbook-run-rewrite-capture-failure.json",
        "sw-runbook.json",
    );

    let output = run_in_dir(&["run"], &dir);

    assert_eq!(output.status.code(), Some(2));
    assert!(!dir.join("README.md").exists());

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("Rewrite capture_as failed for entry:"));
    assert!(stderr.contains("\"capture_as\": \"continuous_recording_pid\""));
    assert!(stderr.contains("stdout:"));
    assert!(stderr.contains("12283 ./target/other-app.jar"));
    assert!(stderr.contains("stderr:\n(empty)"));
    assert!(stderr.contains(
        "Rewrite capture_as `continuous_recording_pid` matched 0 values; expected exactly one"
    ));
}

#[test]
fn output_rewrite_datetime_shift_preserves_relative_timing() {
    let dir = prepare_workspace();
    write_runbook(
        &dir,
        "sw-runbook-run-output-rewrite-datetime-shift.json",
        "sw-runbook.json",
    );

    let output = run_in_dir(&["run"], &dir);

    assert!(output.status.success());
    let readme = fs::read_to_string(dir.join("README.md")).expect("missing readme output");
    assert!(readme.contains("2077-04-27T12:34:56.789+01:00 INFO Starting"));
    assert!(readme.contains("2077-04-27T12:34:58.789+01:00 INFO Ready"));
}

#[test]
fn output_rewrite_datetime_shift_uses_default_base_when_omitted() {
    let dir = prepare_workspace();
    write_runbook(
        &dir,
        "sw-runbook-run-output-rewrite-datetime-shift-default-base.json",
        "sw-runbook.json",
    );

    let output = run_in_dir(&["run"], &dir);

    assert!(output.status.success());
    let readme = fs::read_to_string(dir.join("README.md")).expect("missing readme output");
    assert!(readme.contains("2077-04-27T12:34:56.789+01:00 INFO Starting"));
    assert!(readme.contains("2077-04-27T12:34:58.789+01:00 INFO Ready"));
}

#[test]
fn output_rewrite_datetime_shift_supports_rfc3339_without_fractional_seconds() {
    let dir = prepare_workspace();
    write_runbook(
        &dir,
        "sw-runbook-run-output-rewrite-datetime-shift-rfc3339-no-fraction.json",
        "sw-runbook.json",
    );

    let output = run_in_dir(&["run"], &dir);

    assert!(output.status.success());
    let readme = fs::read_to_string(dir.join("README.md")).expect("missing readme output");
    assert!(readme.contains("2077-04-27T12:34:56+01:00 INFO Starting"));
    assert!(readme.contains("2077-04-27T12:34:58+01:00 INFO Ready"));
}

#[test]
fn output_rewrite_datetime_shift_supports_rfc3339_nanosecond_precision() {
    let dir = prepare_workspace();
    write_runbook(
        &dir,
        "sw-runbook-run-output-rewrite-datetime-shift-rfc3339-nanos.json",
        "sw-runbook.json",
    );

    let output = run_in_dir(&["run"], &dir);

    assert!(output.status.success());
    let readme = fs::read_to_string(dir.join("README.md")).expect("missing readme output");
    assert!(readme.contains("2077-04-27T12:34:56.789000000+01:00 INFO Starting"));
    assert!(readme.contains("2077-04-27T12:34:58.789000000+01:00 INFO Ready"));
}

#[test]
fn output_rewrite_datetime_shift_supports_rfc3339_z_without_fractional_seconds() {
    let dir = prepare_workspace();
    write_runbook(
        &dir,
        "sw-runbook-run-output-rewrite-datetime-shift-rfc3339-z-no-fraction.json",
        "sw-runbook.json",
    );

    let output = run_in_dir(&["run"], &dir);

    assert!(output.status.success());
    let readme = fs::read_to_string(dir.join("README.md")).expect("missing readme output");
    assert!(readme.contains("2077-04-27T11:34:56Z INFO Starting"));
    assert!(readme.contains("2077-04-27T11:34:58Z INFO Ready"));
}

#[test]
fn output_rewrite_datetime_shift_supports_rfc3339_z_nanosecond_precision() {
    let dir = prepare_workspace();
    write_runbook(
        &dir,
        "sw-runbook-run-output-rewrite-datetime-shift-rfc3339-z-nanos.json",
        "sw-runbook.json",
    );

    let output = run_in_dir(&["run"], &dir);

    assert!(output.status.success());
    let readme = fs::read_to_string(dir.join("README.md")).expect("missing readme output");
    assert!(readme.contains("2077-04-27T11:34:56.789000000Z INFO Starting"));
    assert!(readme.contains("2077-04-27T11:34:58.789000000Z INFO Ready"));
}

#[test]
fn output_rewrite_datetime_shift_supports_rfc1123() {
    let dir = prepare_workspace();
    write_runbook(
        &dir,
        "sw-runbook-run-output-rewrite-datetime-shift-rfc1123.json",
        "sw-runbook.json",
    );

    let output = run_in_dir(&["run"], &dir);

    assert!(output.status.success());
    let readme = fs::read_to_string(dir.join("README.md")).expect("missing readme output");
    assert!(readme.contains("Tue, 27 Apr 2077 12:34:56 GMT INFO Starting"));
    assert!(readme.contains("Tue, 27 Apr 2077 12:34:58 GMT INFO Ready"));
}

#[test]
fn output_rewrite_datetime_shift_can_share_one_anchor_across_formats() {
    let dir = prepare_workspace();
    write_runbook(
        &dir,
        "sw-runbook-run-output-rewrite-datetime-shift-shared-anchor.json",
        "sw-runbook.json",
    );

    let output = run_in_dir(&["run"], &dir);

    assert!(output.status.success());
    let readme = fs::read_to_string(dir.join("README.md")).expect("missing readme output");
    assert!(readme.contains("2077-04-27T12:34:56.789+01:00 INFO Main"));
    assert!(readme.contains("Tue, 27 Apr 2077 12:34:58 GMT INFO Http"));
    assert!(readme.contains("audio_20770427_123459"));
}

#[test]
fn output_rewrite_datetime_shift_can_reuse_one_anchor_across_commands() {
    let dir = prepare_workspace();
    write_runbook(
        &dir,
        "sw-runbook-valid-output-rewrite-datetime-shift-use-cross-command.json",
        "sw-runbook.json",
    );

    let output = run_in_dir(&["run"], &dir);

    assert!(output.status.success());
    let readme = fs::read_to_string(dir.join("README.md")).expect("missing readme output");
    assert!(readme.contains("2077-04-27T12:34:56.789+01:00 INFO Main"));
    assert!(readme.contains("Tue, 27 Apr 2077 12:34:58 GMT INFO Http"));
    assert!(readme.contains("audio_20770427_123459"));
}

#[test]
fn output_rewrite_datetime_shift_supports_time_only_custom_formats() {
    let dir = prepare_workspace();
    write_runbook(
        &dir,
        "sw-runbook-run-output-rewrite-datetime-shift-time-only.json",
        "sw-runbook.json",
    );

    let output = run_in_dir(&["run"], &dir);

    assert!(output.status.success());
    let readme = fs::read_to_string(dir.join("README.md")).expect("missing readme output");
    assert!(readme.contains("Started at 12:34:56.789"));
    assert!(readme.contains("Finished at 12:34:58.289"));
}

#[test]
fn output_rewrite_datetime_shift_supports_custom_formats_with_numeric_offsets() {
    let dir = prepare_workspace();
    write_runbook(
        &dir,
        "sw-runbook-run-output-rewrite-datetime-shift-custom-offset.json",
        "sw-runbook.json",
    );

    let output = run_in_dir(&["run"], &dir);

    assert!(output.status.success());
    let readme = fs::read_to_string(dir.join("README.md")).expect("missing readme output");
    assert!(readme.contains("[27/Apr/2077:12:34:56 +0100] GET /health"));
}

#[test]
fn output_rewrite_datetime_shift_time_only_can_reuse_shared_anchor() {
    let dir = prepare_workspace();
    write_runbook(
        &dir,
        "sw-runbook-run-output-rewrite-datetime-shift-time-only-shared-anchor.json",
        "sw-runbook.json",
    );

    let output = run_in_dir(&["run"], &dir);

    assert!(output.status.success());
    let readme = fs::read_to_string(dir.join("README.md")).expect("missing readme output");
    assert!(readme.contains("2077-04-27T12:34:56.789+01:00 INFO Main"));
    assert!(readme.contains("Started at 12:34:58.289"));
    assert!(readme.contains("Finished at 12:34:59.789"));
}

#[test]
fn output_rewrite_datetime_shift_time_only_wraps_across_midnight() {
    let dir = prepare_workspace();
    write_runbook(
        &dir,
        "sw-runbook-run-output-rewrite-datetime-shift-time-only-wrap.json",
        "sw-runbook.json",
    );

    let output = run_in_dir(&["run"], &dir);

    assert!(output.status.success());
    let readme = fs::read_to_string(dir.join("README.md")).expect("missing readme output");
    assert!(readme.contains("Start 23:59:58.000"));
    assert!(readme.contains("End 00:00:01.000"));
}

#[test]
fn command_capture_raw_stage_supports_later_command_interpolation_and_escape() {
    let dir = prepare_workspace();
    write_runbook(&dir, "sw-runbook-run-capture-raw.json", "sw-runbook.json");

    let output = run_in_dir(&["run"], &dir);

    assert!(output.status.success());
    assert_eq!(
        fs::read_to_string(dir.join("captured-raw.txt")).expect("missing captured-raw.txt"),
        "/tmp/sw-demo-raw/file.txt\n"
    );
    assert_eq!(
        fs::read_to_string(dir.join("captured-literal.txt")).expect("missing captured-literal.txt"),
        "@{generated_path}\n"
    );
    let readme = fs::read_to_string(dir.join("README.md")).expect("missing readme output");
    assert!(readme.contains("printf '%s\\n' '/tmp/sw-demo-raw/file.txt' > captured-raw.txt"));
    assert!(readme.contains("printf '%s\\n' '@{generated_path}' > captured-literal.txt"));
}

#[test]
fn command_interpolation_supports_literal_at_before_capture() {
    let dir = prepare_workspace();
    fs::write(
        dir.join("example.yaml"),
        r#"entries:
  - type: Command
    commands: |
      printf '%s\n' 'sha256:abc123'
    capture:
      - name: digest
        source: stdout
        stage: raw
        pattern: .+

  - type: Command
    commands: |
      printf '%s\n' 'image:tag\@@{digest}' > image.txt
"#,
    )
    .expect("failed to write runbook");

    let output = run_in_dir(&["run", "--input-file", "example.yaml"], &dir);

    assert!(output.status.success());
    assert_eq!(
        fs::read_to_string(dir.join("image.txt")).expect("missing image.txt"),
        "image:tag@sha256:abc123\n"
    );
    let readme = fs::read_to_string(dir.join("README.md")).expect("missing readme output");
    assert!(readme.contains("printf '%s\\n' 'image:tag@sha256:abc123' > image.txt"));
}

#[test]
fn output_rewrite_keep_between_uses_default_exclusive_boundaries() {
    let dir = prepare_workspace();
    write_runbook(
        &dir,
        "sw-runbook-run-output-rewrite-keep-between-default.json",
        "sw-runbook.json",
    );

    let output = run_in_dir(&["run"], &dir);

    assert!(output.status.success());
    let readme = fs::read_to_string(dir.join("README.md")).expect("missing readme output");
    assert!(readme.contains("Kept output"));
    assert!(readme.contains("```\n...\nUsing Java 25.0.2\n...\n```"));
    assert!(!readme.contains("```\n[INFO] before\nUsing Java 25.0.2\n[INFO] after\n```"));
}

#[test]
fn output_rewrite_keep_between_applies_explicit_offsets() {
    let dir = prepare_workspace();
    write_runbook(
        &dir,
        "sw-runbook-run-output-rewrite-keep-between-offsets.json",
        "sw-runbook.json",
    );

    let output = run_in_dir(&["run"], &dir);

    assert!(output.status.success());
    let readme = fs::read_to_string(dir.join("README.md")).expect("missing readme output");
    assert!(readme.contains(
        "```\nbefore context\n[INFO] --- exec:3.6.3:exec (default-cli) @ demo ---\nUsing Java 25.0.2\nBuild successful\n[INFO] ------------------------------------------------------------------------\nafter context\n```"
    ));
}

#[test]
fn output_rewrite_keep_between_leaves_output_unchanged_when_boundary_is_missing() {
    let dir = prepare_workspace();
    write_runbook(
        &dir,
        "sw-runbook-run-output-rewrite-keep-between-missing.json",
        "sw-runbook.json",
    );

    let output = run_in_dir(&["run"], &dir);

    assert!(output.status.success());
    let readme = fs::read_to_string(dir.join("README.md")).expect("missing readme output");
    assert!(readme.contains("```\n[INFO] before\nUsing Java 25.0.2\n[INFO] after\n```"));
}

#[test]
fn output_rewrite_keep_between_can_hide_trim_markers() {
    let dir = prepare_workspace();
    write_runbook(
        &dir,
        "sw-runbook-run-output-rewrite-keep-between-no-markers.json",
        "sw-runbook.json",
    );

    let output = run_in_dir(&["run"], &dir);

    assert!(output.status.success());
    let readme = fs::read_to_string(dir.join("README.md")).expect("missing readme output");
    assert!(readme.contains("Kept output without markers"));
    assert!(readme.contains("```\nUsing Java 25.0.2\n```"));
    assert!(!readme.contains("```\n...\nUsing Java 25.0.2\n...\n```"));
}

#[test]
fn output_rewrite_keep_between_can_show_only_a_leading_trim_marker() {
    let dir = prepare_workspace();
    write_runbook(
        &dir,
        "sw-runbook-run-output-rewrite-keep-between-start-only-markers.json",
        "sw-runbook.json",
    );

    let output = run_in_dir(&["run"], &dir);

    assert!(output.status.success());
    let readme = fs::read_to_string(dir.join("README.md")).expect("missing readme output");
    assert!(readme.contains("Kept output with leading trim marker"));
    assert!(readme.contains(
        "```\n...\n================================================================================\n=== Performance Results ===\n================================================================================\nUse Compact Object Headers:   false\nHeap Size:                    96M\nFull GC Count:                0\n================================================================================\n```"
    ));
    assert!(!readme.contains(
        "```\n...\n================================================================================\n=== Performance Results ===\n================================================================================\nUse Compact Object Headers:   false\nHeap Size:                    96M\nFull GC Count:                0\n================================================================================\n...\n```"
    ));
}

#[test]
fn output_rewrite_keep_between_can_show_only_a_trailing_trim_marker() {
    let dir = prepare_workspace();
    write_runbook(
        &dir,
        "sw-runbook-run-output-rewrite-keep-between-end-only.json",
        "sw-runbook.json",
    );

    let output = run_in_dir(&["run"], &dir);

    assert!(output.status.success());
    let readme = fs::read_to_string(dir.join("README.md")).expect("missing readme output");
    assert!(readme.contains("Kept output with trailing trim marker"));
    assert!(readme.contains(
        "```\n================================================================================\n=== Performance Results ===\n================================================================================\nUse Compact Object Headers:   false\nHeap Size:                    96M\nFull GC Count:                0\n================================================================================\n...\n```"
    ));
    assert!(!readme.contains(
        "```\n...\n================================================================================\n=== Performance Results ===\n================================================================================\nUse Compact Object Headers:   false\nHeap Size:                    96M\nFull GC Count:                0\n================================================================================\n...\n```"
    ));
}

#[test]
fn output_rewrite_keep_between_can_keep_from_start_to_end_without_trim_markers() {
    let dir = prepare_workspace();
    write_runbook(
        &dir,
        "sw-runbook-run-output-rewrite-keep-between-start-to-end.json",
        "sw-runbook.json",
    );

    let output = run_in_dir(&["run"], &dir);

    assert!(output.status.success());
    let readme = fs::read_to_string(dir.join("README.md")).expect("missing readme output");
    assert!(readme.contains("Kept output from start to end"));
    assert!(readme.contains(
        "```\n================================================================================\n=== Performance Results ===\n================================================================================\nUse Compact Object Headers:   false\nHeap Size:                    96M\nFull GC Count:                0\n================================================================================\n```"
    ));
    assert!(!readme.contains(
        "```\n[INFO] before\n================================================================================"
    ));
}

#[test]
fn output_rewrite_keep_between_supports_regex_boundaries() {
    let dir = prepare_workspace();
    fs::write(
        dir.join("sw-runbook.yaml"),
        r#"entries:
  - type: Command
    commands: |
      cat <<'EOF'
      Understood. I'll keep commits scoped.
      OpenAI Codex v0.128.0 (research preview)
      --------
      session id: 019dfb55-a188-7263-84ae-660192b72475
      --------
      user
      Keep commits coherent.

      codex
      Understood. I'll keep commits scoped to one logical change.
      tokens used
      2.646
      EOF
    output:
      rewrite:
        - type: keep_between
          start_pattern: '^session id: [0-9a-fA-F-]+$'
          end_pattern: '^tokens used$'
          start_offset: 0
          end_offset: -1
          show_trim_markers: false
"#,
    )
    .expect("failed to write runbook");

    let output = run_in_dir(&["run", "--input-file", "sw-runbook.yaml"], &dir);

    assert!(output.status.success());
    let readme = fs::read_to_string(dir.join("README.md")).expect("missing readme output");
    assert!(readme.contains(
        "```\nsession id: 019dfb55-a188-7263-84ae-660192b72475\n--------\nuser\nKeep commits coherent.\n\ncodex\nUnderstood. I'll keep commits scoped to one logical change.\n```"
    ));
    assert!(
        !readme.contains("```\nOpenAI Codex v0.128.0 (research preview)\n--------\nsession id:")
    );
    assert!(!readme.contains(
        "Understood. I'll keep commits scoped to one logical change.\ntokens used\n2.646\n```"
    ));
}

#[test]
fn output_rewrite_limit_lines_supports_line_limits_and_markers() {
    let dir = prepare_workspace();
    fs::write(
        dir.join("sw-runbook.yaml"),
        r#"entries:
  - type: Command
    commands: |
      printf '%s\n' 'line 1' 'line 2' 'line 3' 'line 4' 'line 5'
    output:
      caption: First lines
      rewrite:
        - type: limit_lines
          first: 2

  - type: Command
    commands: |
      printf '%s\n' 'line 1' 'line 2' 'line 3' 'line 4' 'line 5'
    output:
      caption: Last lines
      rewrite:
        - type: limit_lines
          last: 2

  - type: Command
    commands: |
      printf '%s\n' 'line 1' 'line 2' 'line 3' 'line 4' 'line 5' 'line 6'
    output:
      caption: First and last lines
      rewrite:
        - type: limit_lines
          first: 2
          last: 2

  - type: Command
    commands: |
      printf '%s\n' 'line 1' 'line 2' 'line 3' 'line 4' 'line 5' 'line 6'
    output:
      caption: Overlapping limits
      rewrite:
        - type: limit_lines
          first: 4
          last: 4

  - type: Command
    commands: |
      printf '%s\n' 'line 1' 'line 2' 'line 3' 'line 4' 'line 5' 'line 6'
    output:
      caption: Hidden trim marker
      rewrite:
        - type: limit_lines
          first: 2
          last: 2
          show_trim_marker: false

  - type: Command
    commands: |
      printf '%s\n' 'line 1' 'line 2' 'line 3'
    output:
      caption: No omitted lines
      rewrite:
        - type: limit_lines
          first: 10
"#,
    )
    .expect("failed to write runbook");

    let output = run_in_dir(&["run"], &dir);

    assert!(output.status.success());
    let readme = fs::read_to_string(dir.join("README.md")).expect("missing readme output");
    assert!(readme.contains("First lines\n\n```\nline 1\nline 2\n...\n```"));
    assert!(readme.contains("Last lines\n\n```\n...\nline 4\nline 5\n```"));
    assert!(
        readme.contains("First and last lines\n\n```\nline 1\nline 2\n...\nline 5\nline 6\n```")
    );
    assert!(readme.contains(
        "Overlapping limits\n\n```\nline 1\nline 2\nline 3\nline 4\nline 5\nline 6\n```"
    ));
    assert!(readme.contains("Hidden trim marker\n\n```\nline 1\nline 2\nline 5\nline 6\n```"));
    assert!(readme.contains("No omitted lines\n\n```\nline 1\nline 2\nline 3\n```"));
}

#[test]
fn command_capture_rewritten_stage_uses_rewritten_stdout() {
    let dir = prepare_workspace();
    write_runbook(
        &dir,
        "sw-runbook-run-capture-rewritten.json",
        "sw-runbook.json",
    );

    let output = run_in_dir(&["run"], &dir);

    assert!(output.status.success());
    assert_eq!(
        fs::read_to_string(dir.join("captured-rewritten.txt"))
            .expect("missing captured-rewritten.txt"),
        "./target/audio/demo.mp3\n"
    );
}

#[test]
fn command_capture_raw_stage_can_use_stderr() {
    let dir = prepare_workspace();
    fs::write(
        dir.join("sw-runbook.yaml"),
        r#"entries:
  - type: Command
    commands: |
      printf 'session id: 019dfb66-0c37-7243-a804-bcae47d4cf89\n' >&2
    capture:
      - name: session_id
        source: stderr
        stage: raw
        pattern: 'session id: ([0-9a-fA-F-]+)'

  - type: Command
    commands: |
      printf '%s\n' '@{session_id}' > captured-stderr.txt
"#,
    )
    .expect("failed to write runbook");

    let output = run_in_dir(&["run"], &dir);

    assert!(output.status.success());
    assert_eq!(
        fs::read_to_string(dir.join("captured-stderr.txt")).expect("missing captured-stderr.txt"),
        "019dfb66-0c37-7243-a804-bcae47d4cf89\n"
    );
}

#[test]
fn command_capture_rewritten_stage_can_use_rewritten_stderr() {
    let dir = prepare_workspace();
    fs::write(
        dir.join("sw-runbook.yaml"),
        r#"entries:
  - type: Command
    commands: |
      printf 'session id: 019dfb66-0c37-7243-a804-bcae47d4cf89\n' >&2
    output:
      stream: stderr
      rewrite:
        - type: replace
          pattern: 'session id: [0-9a-fA-F-]+'
          replacement: 'session id: stable-session'
    capture:
      - name: session_id
        source: stderr
        stage: rewritten
        pattern: 'session id: ([a-z-]+)'

  - type: Command
    commands: |
      printf '%s\n' '@{session_id}' > captured-rewritten-stderr.txt
"#,
    )
    .expect("failed to write runbook");

    let output = run_in_dir(&["run"], &dir);

    assert!(output.status.success());
    assert_eq!(
        fs::read_to_string(dir.join("captured-rewritten-stderr.txt"))
            .expect("missing captured-rewritten-stderr.txt"),
        "stable-session\n"
    );
}

#[test]
fn command_capture_fails_when_pattern_matches_multiple_values() {
    let dir = prepare_workspace();
    write_runbook(
        &dir,
        "sw-runbook-run-capture-multiple-failure.json",
        "sw-runbook.json",
    );

    let output = run_in_dir(&["run"], &dir);

    assert_eq!(output.status.code(), Some(2));
    assert!(!dir.join("README.md").exists());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("Command capture `token` matched 2 values"));
}

#[test]
fn markdown_interpolates_earlier_captured_values_and_preserves_escaped_literals() {
    let dir = prepare_workspace();
    write_runbook(
        &dir,
        "sw-runbook-run-markdown-interpolation-earlier-capture.json",
        "sw-runbook.json",
    );

    let output = run_in_dir(&["run"], &dir);

    assert!(output.status.success());
    let readme = fs::read_to_string(dir.join("README.md")).expect("missing readme output");
    assert!(readme.contains("Captured file: `audio_20770427_123500.mp3`"));
    assert!(readme.contains("Literal example: `@{audio_file_1}`"));
}

#[test]
fn markdown_interpolation_supports_literal_at_before_capture() {
    let dir = prepare_workspace();
    fs::write(
        dir.join("example.yaml"),
        r#"entries:
  - type: Command
    commands: |
      printf '%s\n' 'sha256:abc123'
    capture:
      - name: digest
        source: stdout
        stage: raw
        pattern: .+

  - type: Markdown
    contents: |
      FROM example.com/image:25.0.3\@@{digest}
"#,
    )
    .expect("failed to write runbook");

    let output = run_in_dir(&["run", "--input-file", "example.yaml"], &dir);

    assert!(output.status.success());
    let readme = fs::read_to_string(dir.join("README.md")).expect("missing readme output");
    assert!(readme.contains("FROM example.com/image:25.0.3@sha256:abc123"));
}

#[test]
fn markdown_interpolates_later_captured_values() {
    let dir = prepare_workspace();
    write_runbook(
        &dir,
        "sw-runbook-run-markdown-interpolation-later-capture.json",
        "sw-runbook.json",
    );

    let output = run_in_dir(&["run"], &dir);

    assert!(output.status.success());
    let readme = fs::read_to_string(dir.join("README.md")).expect("missing readme output");
    assert!(readme.contains("Captured file: `audio_20770427_123500.mp3`"));
    assert!(readme.contains("Literal example: `@{audio_file_1}`"));
}

#[test]
fn markdown_arithmetic_interpolates_numeric_captures_with_operator_precedence() {
    let dir = prepare_workspace();
    fs::write(
        dir.join("example.yaml"),
        r#"entries:
  - type: Markdown
    contents: |
      Difference: @{= end - start }
      Total: @{= (end - start) * 2 + 1 }
      Half: @{= bare / 2 }
      Original: @{start}

  - type: Command
    commands: printf '%s\n' 'start=1,234.5 end=1,300.25 bare=5.5'
    capture:
      - name: start
        source: stdout
        stage: raw
        pattern: 'start=([^ ]+)'
        parse_as:
          type: number
          locale: en
      - name: end
        source: stdout
        stage: raw
        pattern: 'end=([^ ]+)'
        parse_as:
          type: number
          decimal_separator: .
          grouping_separator: ','
      - name: bare
        source: stdout
        stage: raw
        pattern: 'bare=(.+)'
        parse_as:
          type: number
"#,
    )
    .expect("failed to write runbook");

    let output = run_in_dir(&["run", "--input-file", "example.yaml"], &dir);

    assert!(output.status.success());
    let readme = fs::read_to_string(dir.join("README.md")).expect("missing readme output");
    assert!(readme.contains("Difference: 65.75"));
    assert!(readme.contains("Total: 132.5"));
    assert!(readme.contains("Half: 2.75"));
    assert!(readme.contains("Original: 1,234.5"));
}

#[test]
fn markdown_arithmetic_supports_german_numeric_captures() {
    let dir = prepare_workspace();
    fs::write(
        dir.join("example.yaml"),
        r#"entries:
  - type: Command
    commands: printf '%s\n' 'left=1.234,50 right=234,25'
    capture:
      - name: left
        source: stdout
        stage: raw
        pattern: 'left=([^ ]+)'
        parse_as:
          type: number
          locale: de
      - name: right
        source: stdout
        stage: raw
        pattern: 'right=([^ ]+)'
        parse_as:
          type: number
          locale: de-DE
  - type: Markdown
    contents: 'Difference: @{= left - right }'
"#,
    )
    .expect("failed to write runbook");

    let output = run_in_dir(&["run", "--input-file", "example.yaml"], &dir);

    assert!(output.status.success());
    let readme = fs::read_to_string(dir.join("README.md")).expect("missing readme output");
    assert!(readme.contains("Difference: 1000.25"));
}

#[test]
fn markdown_arithmetic_uses_the_explicit_system_numeric_locale() {
    let dir = prepare_workspace();
    fs::write(
        dir.join("example.yaml"),
        r#"entries:
  - type: Command
    commands: printf '%s\n' 'value=1.5'
    capture:
      - name: value
        source: stdout
        stage: raw
        pattern: 'value=(.+)'
        parse_as:
          type: number
          locale: system
  - type: Markdown
    contents: 'Result: @{= value + 1 }'
"#,
    )
    .expect("failed to write runbook");

    let output = Command::new(env!("CARGO_BIN_EXE_sw"))
        .args(["run", "--input-file", "example.yaml"])
        .current_dir(&dir)
        .env("LC_NUMERIC", "C")
        .env_remove("LC_ALL")
        .output()
        .expect("failed to execute sw");

    assert!(output.status.success());
    let readme = fs::read_to_string(dir.join("README.md")).expect("missing readme output");
    assert!(readme.contains("Result: 2.5"));
}

#[test]
fn markdown_arithmetic_fails_for_capture_without_numeric_parsing() {
    let dir = prepare_workspace();
    fs::write(
        dir.join("example.yaml"),
        r#"entries:
  - type: Command
    commands: printf '%s\n' 'value=5'
    capture:
      - name: value
        source: stdout
        stage: raw
        pattern: 'value=(.+)'
  - type: Markdown
    contents: 'Difference: @{= value - 1 }'
"#,
    )
    .expect("failed to write runbook");

    let output = run_in_dir(&["run", "--input-file", "example.yaml"], &dir);

    assert_eq!(output.status.code(), Some(2));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("`value` has no parsed numeric value"));
}

#[test]
fn numeric_capture_fails_when_value_does_not_match_declared_parsing_rules() {
    let dir = prepare_workspace();
    fs::write(
        dir.join("example.yaml"),
        r#"entries:
  - type: Command
    commands: printf '%s\n' 'value=1,5'
    capture:
      - name: value
        source: stdout
        stage: raw
        pattern: 'value=(.+)'
        parse_as:
          type: number
"#,
    )
    .expect("failed to write runbook");

    let output = run_in_dir(&["run", "--input-file", "example.yaml"], &dir);

    assert_eq!(output.status.code(), Some(2));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("could not parse numeric value `1,5`"));
}

#[test]
fn markdown_arithmetic_failure_runs_registered_cleanup() {
    let dir = prepare_workspace();
    fs::write(
        dir.join("example.yaml"),
        r#"entries:
  - type: Command
    commands: printf '%s\n' 'value=5'
    cleanup: printf 'cleaned\n' > cleanup-marker.txt
    capture:
      - name: value
        source: stdout
        stage: raw
        pattern: 'value=(.+)'
  - type: Markdown
    contents: 'Difference: @{= value - 1 }'
"#,
    )
    .expect("failed to write runbook");

    let output = run_in_dir(&["run", "--input-file", "example.yaml"], &dir);

    assert_eq!(output.status.code(), Some(2));
    assert_eq!(
        fs::read_to_string(dir.join("cleanup-marker.txt")).expect("missing cleanup marker"),
        "cleaned\n"
    );
}

#[test]
fn xml_output_content_type_uses_xml_fenced_block() {
    let dir = prepare_workspace();
    write_runbook(&dir, "sw-runbook-run-output-xml.json", "sw-runbook.json");

    let output = run_in_dir(&["run"], &dir);

    assert!(output.status.success());
    let readme = fs::read_to_string(dir.join("README.md")).expect("missing readme output");
    assert!(readme.contains("```xml\n<name>Albert Attard</name>\n```"));
}

#[test]
fn display_file_java_uses_java_fenced_block() {
    let dir = prepare_workspace();
    write_runbook(&dir, "sw-runbook-run-display-file.json", "sw-runbook.json");
    fs::write(
        dir.join("Example.java"),
        "public class Example {\n    public static void main(String[] args) {}\n}\n",
    )
    .expect("failed to write Example.java");

    let output = run_in_dir(&["run"], &dir);

    assert!(output.status.success());
    let readme = fs::read_to_string(dir.join("README.md")).expect("missing readme output");
    assert!(readme.contains("# Display file"));
    assert!(readme.contains("```java\npublic class Example {"));
}

#[test]
fn display_file_sql_uses_sql_fenced_block() {
    let dir = prepare_workspace();
    write_runbook(
        &dir,
        "sw-runbook-run-display-file-sql.json",
        "sw-runbook.json",
    );
    fs::write(
        dir.join("V1__create_database.sql"),
        "CREATE TABLE users (\n    id BIGINT PRIMARY KEY,\n    email VARCHAR(255) NOT NULL\n);\n",
    )
    .expect("failed to write V1__create_database.sql");

    let output = run_in_dir(&["run"], &dir);

    assert!(output.status.success());
    let readme = fs::read_to_string(dir.join("README.md")).expect("missing readme output");
    assert!(readme.contains("# Display SQL file"));
    assert!(readme.contains("```sql\nCREATE TABLE users ("));
}

#[test]
fn display_file_xml_uses_xml_fenced_block() {
    let dir = prepare_workspace();
    write_runbook(
        &dir,
        "sw-runbook-run-display-file-xml.json",
        "sw-runbook.json",
    );
    fs::write(
        dir.join("pom.xml"),
        "<project>\n  <modelVersion>4.0.0</modelVersion>\n  <artifactId>sw</artifactId>\n</project>\n",
    )
    .expect("failed to write pom.xml");

    let output = run_in_dir(&["run"], &dir);

    assert!(output.status.success());
    let readme = fs::read_to_string(dir.join("README.md")).expect("missing readme output");
    assert!(readme.contains("# Display XML file"));
    assert!(readme.contains("```xml\n<project>"));
}

#[test]
fn display_file_markdown_uses_markdown_fenced_block() {
    let dir = prepare_workspace();
    write_runbook(
        &dir,
        "sw-runbook-run-display-file-markdown.yaml",
        "sw-runbook.yaml",
    );
    fs::write(
        dir.join("SKILL.md"),
        "---\nname: create-scope\n---\n# Create Scope\n",
    )
    .expect("failed to write SKILL.md");

    let output = run_in_dir(&["run"], &dir);

    assert!(output.status.success());
    let readme = fs::read_to_string(dir.join("README.md")).expect("missing readme output");
    assert!(readme.contains("# Display Markdown file"));
    assert!(
        readme.contains("   ```markdown\n   ---\n   name: create-scope\n   ---\n   ...\n   ```")
    );
}

#[test]
fn display_file_shell_script_uses_shell_fenced_block() {
    let dir = prepare_workspace();
    fs::write(
        dir.join("sw-runbook.yaml"),
        "entries:\n  - type: DisplayFile\n    path: ./setup.sh\n",
    )
    .expect("failed to write runbook");
    fs::write(dir.join("setup.sh"), "#!/usr/bin/env sh\necho ready\n")
        .expect("failed to write setup.sh");

    let output = run_in_dir(&["run"], &dir);

    assert!(output.status.success());
    let readme = fs::read_to_string(dir.join("README.md")).expect("missing readme output");
    assert!(readme.contains("```shell\n#!/usr/bin/env sh\necho ready\n```"));
}

#[test]
fn display_file_json_detection_preserves_contents_indent_and_explicit_override() {
    let dir = prepare_workspace();
    fs::write(
        dir.join("sw-runbook.yaml"),
        "entries:\n  - type: DisplayFile\n    path: ./data.json\n    indent: 3\n  - type: DisplayFile\n    path: ./data.json\n    content_type: text\n",
    )
    .expect("failed to write runbook");
    fs::write(dir.join("data.json"), "{\n  \"name\": \"Albert\"\n}\n")
        .expect("failed to write JSON file");

    let output = run_in_dir(&["run"], &dir);

    assert!(output.status.success());
    let readme = fs::read_to_string(dir.join("README.md")).expect("missing readme output");
    assert!(readme.contains("   ```json\n   {\n     \"name\": \"Albert\"\n   }\n   ```"));
    assert!(readme.contains("```text\n{\n  \"name\": \"Albert\"\n}\n```"));
}

#[test]
fn display_file_yaml_extensions_use_yaml_fenced_blocks() {
    let dir = prepare_workspace();
    fs::write(
        dir.join("sw-runbook.yaml"),
        "entries:\n  - type: DisplayFile\n    path: ./application.yaml\n  - type: DisplayFile\n    path: ./application.yml\n",
    )
    .expect("failed to write runbook");
    fs::write(dir.join("application.yaml"), "server:\n  port: 8080\n")
        .expect("failed to write application.yaml");
    fs::write(dir.join("application.yml"), "logging:\n  level: info\n")
        .expect("failed to write application.yml");

    let output = run_in_dir(&["run"], &dir);

    assert!(output.status.success());
    let readme = fs::read_to_string(dir.join("README.md")).expect("missing readme output");
    assert!(readme.contains("```yaml\nserver:\n  port: 8080\n```"));
    assert!(readme.contains("```yaml\nlogging:\n  level: info\n```"));
}

#[test]
fn display_file_properties_content_type_uses_properties_fenced_block() {
    let dir = prepare_workspace();
    fs::write(
        dir.join("sw-runbook.yaml"),
        "entries:\n  - type: DisplayFile\n    path: ./META-INF/MANIFEST.MF\n    content_type: properties\n",
    )
    .expect("failed to write runbook");
    fs::create_dir_all(dir.join("META-INF")).expect("failed to create META-INF directory");
    fs::write(
        dir.join("META-INF/MANIFEST.MF"),
        "Manifest-Version: 1.0\nMain-Class: demo.Application\n",
    )
    .expect("failed to write manifest");

    let output = run_in_dir(&["run"], &dir);

    assert!(output.status.success());
    let readme = fs::read_to_string(dir.join("README.md")).expect("missing readme output");
    assert!(
        readme.contains("```properties\nManifest-Version: 1.0\nMain-Class: demo.Application\n```")
    );
}

#[test]
fn display_file_dockerfile_name_uses_dockerfile_fenced_block() {
    let dir = prepare_workspace();
    fs::create_dir_all(dir.join("containers")).expect("failed to create containers directory");
    fs::write(
        dir.join("sw-runbook.yaml"),
        "entries:\n  - type: DisplayFile\n    path: containers/Dockerfile-Java8\n",
    )
    .expect("failed to write runbook");
    fs::write(
        dir.join("containers/Dockerfile-Java8"),
        "FROM eclipse-temurin:8\nRUN java -version\n",
    )
    .expect("failed to write Dockerfile-Java8");

    let output = run_in_dir(&["run"], &dir);

    assert!(output.status.success());
    let readme = fs::read_to_string(dir.join("README.md")).expect("missing readme output");
    assert!(readme.contains("```dockerfile\nFROM eclipse-temurin:8\nRUN java -version\n```"));
}

#[test]
fn display_file_lowercase_dockerfile_content_type_overrides_unrecognized_extension() {
    let dir = prepare_workspace();
    fs::write(
        dir.join("sw-runbook.yaml"),
        "entries:\n  - type: DisplayFile\n    path: ./ContainerSpec\n    content_type: dockerfile\n",
    )
    .expect("failed to write runbook");
    fs::write(dir.join("ContainerSpec"), "FROM debian:stable-slim\n")
        .expect("failed to write ContainerSpec");

    let output = run_in_dir(&["run"], &dir);

    assert!(output.status.success());
    let readme = fs::read_to_string(dir.join("README.md")).expect("missing readme output");
    assert!(readme.contains("```dockerfile\nFROM debian:stable-slim\n```"));
}

#[test]
fn display_file_uppercase_dockerfile_content_type_preserves_requested_fence_label() {
    let dir = prepare_workspace();
    fs::write(
        dir.join("sw-runbook.yaml"),
        "entries:\n  - type: DisplayFile\n    path: ./ContainerSpec\n    content_type: Dockerfile\n",
    )
    .expect("failed to write runbook");
    fs::write(dir.join("ContainerSpec"), "FROM debian:stable-slim\n")
        .expect("failed to write ContainerSpec");

    let output = run_in_dir(&["run"], &dir);

    assert!(output.status.success());
    let readme = fs::read_to_string(dir.join("README.md")).expect("missing readme output");
    assert!(readme.contains("```Dockerfile\nFROM debian:stable-slim\n```"));
}

#[test]
fn display_file_java_transform_can_collapse_a_method_body() {
    let dir = prepare_workspace();
    write_runbook(
        &dir,
        "sw-runbook-run-display-file-transform-java-default.json",
        "sw-runbook.json",
    );
    fs::write(
        dir.join("Example.java"),
        "public final class Example {\n    public void initialize(final int moduloDivisor) {\n        int remainder = moduloDivisor % 2;\n        System.out.println(remainder);\n    }\n}\n",
    )
    .expect("failed to write Example.java");

    let output = run_in_dir(&["run"], &dir);

    assert!(output.status.success());
    let readme = fs::read_to_string(dir.join("README.md")).expect("missing readme output");
    assert!(
        readme.contains(
            "public void initialize(final int moduloDivisor) { /* Closed for brevity */ }"
        )
    );
    assert!(!readme.contains("System.out.println"));
}

#[test]
fn display_file_can_render_a_bounded_line_range() {
    let dir = prepare_workspace();
    write_runbook(
        &dir,
        "sw-runbook-run-display-file-line-range.json",
        "sw-runbook.json",
    );
    fs::write(dir.join("Example.java"), "line 1\nline 2\nline 3\nline 4\n")
        .expect("failed to write Example.java");

    let output = run_in_dir(&["run"], &dir);

    assert!(output.status.success());
    let readme = fs::read_to_string(dir.join("README.md")).expect("missing readme output");
    assert!(readme.contains("```java\n...\nline 2\nline 3\n...\n```"));
    assert!(!readme.contains("line 1"));
    assert!(!readme.contains("line 4"));
}

#[test]
fn display_file_line_count_without_start_line_renders_from_the_first_line() {
    let dir = prepare_workspace();
    fs::write(
        dir.join("sw-runbook.yaml"),
        "entries:\n  - type: DisplayFile\n    path: ./Example.java\n    line_count: 2\n",
    )
    .expect("failed to write runbook");
    fs::write(dir.join("Example.java"), "line 1\nline 2\nline 3\n")
        .expect("failed to write Example.java");

    let output = run_in_dir(&["run"], &dir);

    assert!(output.status.success());
    let readme = fs::read_to_string(dir.join("README.md")).expect("missing readme output");
    assert!(readme.contains("```java\nline 1\nline 2\n...\n```"));
    assert!(!readme.contains("line 3"));
}

#[test]
fn display_file_line_range_marks_each_omitted_boundary_by_default() {
    let dir = prepare_workspace();
    fs::write(
        dir.join("sw-runbook.yaml"),
        "entries:\n  - type: DisplayFile\n    path: ./Example.java\n    start_line: 2\n    line_count: 2\n",
    )
    .expect("failed to write runbook");
    fs::write(
        dir.join("Example.java"),
        "line 1\nline 2\nline 3\nline 4\nline 5\n",
    )
    .expect("failed to write Example.java");

    let output = run_in_dir(&["run"], &dir);

    assert!(output.status.success());
    let readme = fs::read_to_string(dir.join("README.md")).expect("missing readme output");
    assert!(readme.contains("```java\n...\nline 2\nline 3\n...\n```"));
}

#[test]
fn display_file_trim_markers_can_be_suppressed() {
    let dir = prepare_workspace();
    fs::write(
        dir.join("sw-runbook.yaml"),
        "entries:\n  - type: DisplayFile\n    path: ./Example.java\n    start_line: 2\n    line_count: 2\n    show_trim_markers: false\n",
    )
    .expect("failed to write runbook");
    fs::write(dir.join("Example.java"), "line 1\nline 2\nline 3\nline 4\n")
        .expect("failed to write Example.java");

    let output = run_in_dir(&["run"], &dir);

    assert!(output.status.success());
    let readme = fs::read_to_string(dir.join("README.md")).expect("missing readme output");
    assert!(readme.contains("```java\nline 2\nline 3\n```"));
    assert!(!readme.contains("..."));
}

#[test]
fn display_file_start_line_trim_marker_can_be_suppressed() {
    let dir = prepare_workspace();
    fs::write(
        dir.join("sw-runbook.yaml"),
        "entries:\n  - type: DisplayFile\n    path: ./Example.java\n    start_line: 2\n    show_trim_markers: false\n",
    )
    .expect("failed to write runbook");
    fs::write(dir.join("Example.java"), "line 1\nline 2\nline 3\n")
        .expect("failed to write Example.java");

    let output = run_in_dir(&["run"], &dir);

    assert!(output.status.success());
    let readme = fs::read_to_string(dir.join("README.md")).expect("missing readme output");
    assert!(readme.contains("```java\nline 2\nline 3\n```"));
    assert!(!readme.contains("..."));
}

#[test]
fn display_file_does_not_mark_a_range_that_reaches_both_file_boundaries() {
    let dir = prepare_workspace();
    fs::write(
        dir.join("sw-runbook.yaml"),
        "entries:\n  - type: DisplayFile\n    path: ./Example.java\n    line_count: 2\n",
    )
    .expect("failed to write runbook");
    fs::write(dir.join("Example.java"), "line 1\nline 2\n").expect("failed to write Example.java");

    let output = run_in_dir(&["run"], &dir);

    assert!(output.status.success());
    let readme = fs::read_to_string(dir.join("README.md")).expect("missing readme output");
    assert!(readme.contains("```java\nline 1\nline 2\n```"));
    assert!(!readme.contains("..."));
}

#[test]
fn display_file_can_render_from_start_line_to_end_of_file() {
    let dir = prepare_workspace();
    write_runbook(
        &dir,
        "sw-runbook-run-display-file-start-line.json",
        "sw-runbook.json",
    );
    fs::write(dir.join("Example.java"), "line 1\nline 2\nline 3\nline 4\n")
        .expect("failed to write Example.java");

    let output = run_in_dir(&["run"], &dir);

    assert!(output.status.success());
    let readme = fs::read_to_string(dir.join("README.md")).expect("missing readme output");
    assert!(readme.contains("```java\n...\nline 2\nline 3\nline 4\n```"));
    assert!(!readme.contains("line 1"));
}

#[test]
fn display_file_content_type_overrides_unrecognized_extension() {
    let dir = prepare_workspace();
    fs::write(
        dir.join("sw-runbook.yaml"),
        "entries:\n  - type: DisplayFile\n    path: ./PrintCertificateState\n    content_type: java\n",
    )
    .expect("failed to write runbook");
    fs::write(
        dir.join("PrintCertificateState"),
        "class PrintCertificateState {}\n",
    )
    .expect("failed to write source file");

    let output = run_in_dir(&["run"], &dir);

    assert!(output.status.success());
    let readme = fs::read_to_string(dir.join("README.md")).expect("missing readme output");
    assert!(readme.contains("```java\nclass PrintCertificateState {}\n```"));
    assert!(!readme.contains("```text\nclass PrintCertificateState {}\n```"));
}

#[test]
fn display_file_yaml_content_type_overrides_unrecognized_extension() {
    let dir = prepare_workspace();
    fs::write(
        dir.join("sw-runbook.yaml"),
        "entries:\n  - type: DisplayFile\n    path: ./application\n    content_type: yaml\n",
    )
    .expect("failed to write runbook");
    fs::write(dir.join("application"), "server:\n  port: 8080\n")
        .expect("failed to write application");

    let output = run_in_dir(&["run"], &dir);

    assert!(output.status.success());
    let readme = fs::read_to_string(dir.join("README.md")).expect("missing readme output");
    assert!(readme.contains("```yaml\nserver:\n  port: 8080\n```"));
    assert!(!readme.contains("```text\nserver:\n  port: 8080\n```"));
}

#[test]
fn display_file_content_type_takes_precedence_over_extension() {
    let dir = prepare_workspace();
    fs::write(
        dir.join("sw-runbook.yaml"),
        "entries:\n  - type: DisplayFile\n    path: ./Example.java\n    content_type: text\n",
    )
    .expect("failed to write runbook");
    fs::write(dir.join("Example.java"), "class Example {}\n").expect("failed to write source file");

    let output = run_in_dir(&["run"], &dir);

    assert!(output.status.success());
    let readme = fs::read_to_string(dir.join("README.md")).expect("missing readme output");
    assert!(readme.contains("```text\nclass Example {}\n```"));
    assert!(!readme.contains("```java\nclass Example {}\n```"));
}

#[test]
fn display_file_indent_prefixes_the_whole_fenced_block() {
    let dir = prepare_workspace();
    write_runbook(
        &dir,
        "sw-runbook-run-display-file-indent-positive.json",
        "sw-runbook.json",
    );
    fs::write(dir.join("Example.java"), "line 1\n\nline 3\n")
        .expect("failed to write Example.java");

    let output = run_in_dir(&["run"], &dir);

    assert!(output.status.success());
    let readme = fs::read_to_string(dir.join("README.md")).expect("missing readme output");
    assert!(readme.contains("  ```java\n  line 1\n\n  line 3\n  ```"));
}

#[test]
fn display_file_negative_offset_can_remove_leading_spaces() {
    let dir = prepare_workspace();
    write_runbook(
        &dir,
        "sw-runbook-run-display-file-indent-negative.json",
        "sw-runbook.json",
    );
    fs::write(
        dir.join("Example.java"),
        "class Example {\n        public void demo() {\n            if (ready) {\n                work();\n            }\n        }\n}\n",
    )
    .expect("failed to write Example.java");

    let output = run_in_dir(&["run"], &dir);

    assert!(output.status.success());
    let readme = fs::read_to_string(dir.join("README.md")).expect("missing readme output");
    assert!(readme.contains(
        "```java\n...\npublic void demo() {\n    if (ready) {\n        work();\n    }\n}\n...\n```"
    ));
}

#[test]
fn display_file_positive_offset_can_add_leading_spaces_inside_the_fence() {
    let dir = prepare_workspace();
    write_runbook(
        &dir,
        "sw-runbook-run-display-file-offset-positive.json",
        "sw-runbook.json",
    );
    fs::write(dir.join("Example.java"), "line 1\n\nline 3\n")
        .expect("failed to write Example.java");

    let output = run_in_dir(&["run"], &dir);

    assert!(output.status.success());
    let readme = fs::read_to_string(dir.join("README.md")).expect("missing readme output");
    assert!(readme.contains("```java\n    line 1\n\n    line 3\n```"));
}

#[test]
fn display_file_unknown_extension_falls_back_to_text() {
    let dir = prepare_workspace();
    write_runbook(
        &dir,
        "sw-runbook-run-display-file-unknown-extension.json",
        "sw-runbook.json",
    );
    fs::write(dir.join("notes.custom"), "some notes\n").expect("failed to write notes.custom");

    let output = run_in_dir(&["run"], &dir);

    assert!(output.status.success());
    let readme = fs::read_to_string(dir.join("README.md")).expect("missing readme output");
    assert!(readme.contains("```text\nsome notes\n```"));
}

#[test]
fn display_url_rejects_untrusted_https_certificate_in_cli() {
    use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer};
    use std::sync::Arc;

    let cert = CertificateDer::from(include_bytes!("fixtures/tls/server.der").to_vec());
    let key = PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(
        include_bytes!("fixtures/tls/server-key.der").to_vec(),
    ));
    // Match the application's ring provider until TASK-212 selects a replacement.
    #[allow(deprecated)]
    let provider = rustls::crypto::ring::default_provider();
    let config = rustls::ServerConfig::builder_with_provider(Arc::new(provider))
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_no_client_auth()
        .with_single_cert(vec![cert], key)
        .unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    listener.set_nonblocking(true).unwrap();
    let server = thread::spawn(move || {
        let deadline = Instant::now() + Duration::from_secs(10);
        let socket = loop {
            match listener.accept() {
                Ok((socket, _)) => break socket,
                Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                    assert!(Instant::now() < deadline, "CLI did not connect");
                    thread::sleep(Duration::from_millis(10));
                }
                Err(error) => panic!("failed to accept TLS connection: {error}"),
            }
        };
        socket
            .set_read_timeout(Some(Duration::from_secs(10)))
            .unwrap();
        let connection = rustls::ServerConnection::new(Arc::new(config)).unwrap();
        let mut stream = rustls::StreamOwned::new(connection, socket);
        let mut request = [0; 1024];
        assert!(
            stream.read(&mut request).is_err(),
            "untrusted TLS connection was accepted"
        );
    });
    let dir = prepare_workspace();
    fs::write(
        dir.join("sw-runbook.yaml"),
        format!("entries:\n  - type: DisplayUrl\n    url: https://localhost:{port}/file.txt\n"),
    )
    .unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_sw"))
        .args(["run"])
        .current_dir(dir)
        .env("NO_PROXY", "localhost,127.0.0.1")
        .env("no_proxy", "localhost,127.0.0.1")
        .output()
        .unwrap();
    server.join().unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("Failed to fetch DisplayUrl"));
}

#[test]
fn display_url_fetches_and_renders_remote_markdown() {
    let dir = prepare_workspace();
    let url = serve_one_http_response(
        "/skills/create-scope/SKILL.md",
        "200 OK",
        "# Create Scope\n\n  Use this skill.\n  Keep this hidden.\n",
    );
    fs::write(
        dir.join("sw-runbook.yaml"),
        format!(
            "entries:\n  - type: DisplayUrl\n    url: {url}\n    timeout: 10 seconds\n    line_count: 3\n    indent: 3\n    offset: -2\n"
        ),
    )
    .expect("failed to write runbook");

    let output = run_in_dir(&["run"], &dir);

    assert!(output.status.success());
    let readme = fs::read_to_string(dir.join("README.md")).expect("missing readme output");
    assert!(
        readme.contains("   ```markdown\n   # Create Scope\n\n   Use this skill.\n   ...\n   ```")
    );
    assert!(!readme.contains("Keep this hidden"));
}

#[test]
fn display_url_line_range_marks_each_omitted_boundary_by_default() {
    let dir = prepare_workspace();
    let url = serve_one_http_response("/content.txt", "200 OK", "line 1\nline 2\nline 3\nline 4\n");
    fs::write(
        dir.join("sw-runbook.yaml"),
        format!(
            "entries:\n  - type: DisplayUrl\n    url: {url}\n    timeout: 10 seconds\n    start_line: 2\n    line_count: 2\n"
        ),
    )
    .expect("failed to write runbook");

    let output = run_in_dir(&["run"], &dir);

    assert!(output.status.success());
    let readme = fs::read_to_string(dir.join("README.md")).expect("missing readme output");
    assert!(readme.contains("```text\n...\nline 2\nline 3\n...\n```"));
}

#[test]
fn display_url_start_line_marks_leading_omitted_content() {
    let dir = prepare_workspace();
    let url = serve_one_http_response("/content.txt", "200 OK", "line 1\nline 2\nline 3\n");
    fs::write(
        dir.join("sw-runbook.yaml"),
        format!(
            "entries:\n  - type: DisplayUrl\n    url: {url}\n    timeout: 10 seconds\n    start_line: 2\n"
        ),
    )
    .expect("failed to write runbook");

    let output = run_in_dir(&["run"], &dir);

    assert!(output.status.success());
    let readme = fs::read_to_string(dir.join("README.md")).expect("missing readme output");
    assert!(readme.contains("```text\n...\nline 2\nline 3\n```"));
}

#[test]
fn display_url_shell_script_uses_shell_fenced_block() {
    let dir = prepare_workspace();
    let url = serve_one_http_response(
        "/scripts/setup.sh",
        "200 OK",
        "#!/usr/bin/env sh\necho ready\n",
    );
    fs::write(
        dir.join("sw-runbook.yaml"),
        format!("entries:\n  - type: DisplayUrl\n    url: {url}\n"),
    )
    .expect("failed to write runbook");

    let output = run_in_dir(&["run"], &dir);

    assert!(output.status.success());
    let readme = fs::read_to_string(dir.join("README.md")).expect("missing readme output");
    assert!(readme.contains("```shell\n#!/usr/bin/env sh\necho ready\n```"));
}

#[test]
fn display_url_json_path_with_query_and_explicit_override() {
    let dir = prepare_workspace();
    let json_url = serve_one_http_response("/data.json?format=raw", "200 OK", "{\"value\": 1}\n");
    let text_url = serve_one_http_response("/data.json?format=text", "200 OK", "{\"value\": 2}\n");
    fs::write(
        dir.join("sw-runbook.yaml"),
        format!("entries:\n  - type: DisplayUrl\n    url: {json_url}\n  - type: DisplayUrl\n    url: {text_url}\n    content_type: text\n"),
    )
    .expect("failed to write runbook");

    let output = run_in_dir(&["run"], &dir);

    assert!(output.status.success());
    let readme = fs::read_to_string(dir.join("README.md")).expect("missing readme output");
    assert!(readme.contains("```json\n{\"value\": 1}\n```"));
    assert!(readme.contains("```text\n{\"value\": 2}\n```"));
}

#[test]
fn display_url_yaml_extension_uses_yaml_fenced_block() {
    let dir = prepare_workspace();
    let url = serve_one_http_response(
        "/config/application.yml",
        "200 OK",
        "server:\n  port: 8080\n",
    );
    fs::write(
        dir.join("sw-runbook.yaml"),
        format!("entries:\n  - type: DisplayUrl\n    url: {url}\n"),
    )
    .expect("failed to write runbook");

    let output = run_in_dir(&["run"], &dir);

    assert!(output.status.success());
    let readme = fs::read_to_string(dir.join("README.md")).expect("missing readme output");
    assert!(readme.contains("```yaml\nserver:\n  port: 8080\n```"));
}

#[test]
fn display_url_content_type_overrides_url_extension() {
    let dir = prepare_workspace();
    let url = serve_one_http_response("/remote/example.txt", "200 OK", "class Example {}\n");
    fs::write(
        dir.join("sw-runbook.yaml"),
        format!("entries:\n  - type: DisplayUrl\n    url: {url}\n    content_type: java\n"),
    )
    .expect("failed to write runbook");

    let output = run_in_dir(&["run"], &dir);

    assert!(output.status.success());
    let readme = fs::read_to_string(dir.join("README.md")).expect("missing readme output");
    assert!(readme.contains("```java\nclass Example {}\n```"));
    assert!(!readme.contains("```text\nclass Example {}\n```"));
}

#[test]
fn display_url_yaml_content_type_overrides_url_extension() {
    let dir = prepare_workspace();
    let url = serve_one_http_response(
        "/remote/application.txt",
        "200 OK",
        "server:\n  port: 8080\n",
    );
    fs::write(
        dir.join("sw-runbook.yaml"),
        format!("entries:\n  - type: DisplayUrl\n    url: {url}\n    content_type: yaml\n"),
    )
    .expect("failed to write runbook");

    let output = run_in_dir(&["run"], &dir);

    assert!(output.status.success());
    let readme = fs::read_to_string(dir.join("README.md")).expect("missing readme output");
    assert!(readme.contains("```yaml\nserver:\n  port: 8080\n```"));
    assert!(!readme.contains("```text\nserver:\n  port: 8080\n```"));
}

#[test]
fn display_url_dockerfile_content_type_uses_requested_fence_label() {
    let dir = prepare_workspace();
    let url = serve_one_http_response("/remote/example.txt", "200 OK", "FROM alpine:3.20\n");
    fs::write(
        dir.join("sw-runbook.yaml"),
        format!("entries:\n  - type: DisplayUrl\n    url: {url}\n    content_type: dockerfile\n"),
    )
    .expect("failed to write runbook");

    let output = run_in_dir(&["run"], &dir);

    assert!(output.status.success());
    let readme = fs::read_to_string(dir.join("README.md")).expect("missing readme output");
    assert!(readme.contains("```dockerfile\nFROM alpine:3.20\n```"));
}

#[test]
fn display_url_http_error_returns_operational_error() {
    let dir = prepare_workspace();
    let url = serve_one_http_response("/missing.md", "404 Not Found", "missing");
    fs::write(
        dir.join("sw-runbook.yaml"),
        format!("entries:\n  - type: DisplayUrl\n    url: {url}\n"),
    )
    .expect("failed to write runbook");

    let output = run_in_dir(&["run"], &dir);

    assert_eq!(output.status.code(), Some(1));
    assert!(!dir.join("README.md").exists());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("Failed to fetch DisplayUrl"));
    assert!(stderr.contains("HTTP 404"));
}

#[test]
fn display_file_missing_file_returns_operational_error() {
    let dir = prepare_workspace();
    write_runbook(
        &dir,
        "sw-runbook-run-display-file-missing.json",
        "sw-runbook.json",
    );

    let output = run_in_dir(&["run"], &dir);

    assert_eq!(output.status.code(), Some(1));
    assert!(!dir.join("README.md").exists());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("Failed to read"));
    assert!(stderr.contains("missing.java"));
}

#[test]
fn display_file_start_line_beyond_end_of_file_returns_operational_error() {
    let dir = prepare_workspace();
    write_runbook(
        &dir,
        "sw-runbook-run-display-file-start-line.json",
        "sw-runbook.json",
    );
    fs::write(dir.join("Example.java"), "line 1\n").expect("failed to write Example.java");

    let runbook_path = dir.join("sw-runbook.json");
    let contents = fs::read_to_string(&runbook_path).expect("failed to read runbook");
    fs::write(
        &runbook_path,
        contents.replace("\"start_line\": 2", "\"start_line\": 3"),
    )
    .expect("failed to rewrite runbook");

    let output = run_in_dir(&["run"], &dir);

    assert_eq!(output.status.code(), Some(1));
    assert!(!dir.join("README.md").exists());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("DisplayFile start_line 3 is beyond the end"));
}

#[test]
fn display_file_transform_missing_method_returns_render_failure() {
    let dir = prepare_workspace();
    write_runbook(
        &dir,
        "sw-runbook-run-display-file-transform-java-missing-method.json",
        "sw-runbook.json",
    );
    fs::write(
        dir.join("Example.java"),
        "public final class Example {\n    public void initialize() {\n        System.out.println(\"hello\");\n    }\n}\n",
    )
    .expect("failed to write Example.java");

    let output = run_in_dir(&["run"], &dir);

    assert_eq!(output.status.code(), Some(2));
    assert!(!dir.join("README.md").exists());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("DisplayFile transform failed"));
    assert!(stderr.contains("missingMethod"));
}

fn datetime_anchor_command(text: &str, rule: serde_json::Value) -> serde_json::Value {
    serde_json::json!({
        "type": "Command",
        "commands": [format!("printf '%s\\n' '{text}'")],
        "output": {"rewrite": [rule]}
    })
}

fn datetime_anchor_rule(property: &str) -> serde_json::Value {
    serde_json::json!({"type": "datetime_shift", property: "timeline", "format": "rfc3339"})
}

fn write_datetime_anchor_runbook(dir: &Path, entries: Vec<serde_json::Value>) {
    fs::write(
        dir.join("sw-runbook.json"),
        serde_json::to_string(&serde_json::json!({"entries": entries})).unwrap(),
    )
    .unwrap();
}

#[test]
fn datetime_anchor_duplicates_fail_with_and_without_matches_in_blocks_and_commands() {
    for same_block in [false, true] {
        for first_matches in [false, true] {
            for second_matches in [false, true] {
                let dir = prepare_workspace();
                let first_text = if first_matches {
                    "2026-03-12T12:00:00Z"
                } else {
                    "hello"
                };
                let second_text = if second_matches {
                    "2026-03-12T12:00:01Z"
                } else {
                    "hello"
                };
                let mut first = datetime_anchor_command(first_text, datetime_anchor_rule("id"));
                let entries = if same_block {
                    // Separate patterns let either rule independently match nothing.
                    first["commands"] =
                        serde_json::json!([format!("printf '%s\\n' '{first_text} {second_text}'")]);
                    let mut first_rule = datetime_anchor_rule("id");
                    let mut second_rule = datetime_anchor_rule("id");
                    for (rule, matches, pattern) in [
                        (&mut first_rule, first_matches, "2026-03-12T12:00:00Z"),
                        (&mut second_rule, second_matches, "2026-03-12T12:00:01Z"),
                    ] {
                        rule.as_object_mut().unwrap().remove("format");
                        rule["pattern"] =
                            serde_json::json!(if matches { pattern } else { "never-matches" });
                        rule["custom_format"] = serde_json::json!("%Y-%m-%dT%H:%M:%SZ");
                    }
                    first["output"]["rewrite"] = serde_json::json!([first_rule, second_rule]);
                    vec![first]
                } else {
                    vec![
                        first,
                        datetime_anchor_command(second_text, datetime_anchor_rule("id")),
                    ]
                };
                write_datetime_anchor_runbook(&dir, entries);
                let output = run_in_dir(&["run"], &dir);
                assert_eq!(output.status.code(), Some(1));
                let stderr = String::from_utf8_lossy(&output.stderr);
                assert!(
                    stderr.contains("Duplicate datetime_shift id `timeline`"),
                    "{stderr}"
                );
                assert!(stderr.contains(if same_block {
                    "output.rewrite[1]"
                } else {
                    "output.rewrite[0]"
                }));
                assert!(stderr.contains("Offending entry:"));
                assert!(stderr.contains(second_text));
                assert!(!dir.join("README.md").exists());
            }
        }
    }
}

#[test]
fn datetime_anchor_os_alternatives_share_an_executed_timeline() {
    for active_first in [false, true] {
        let dir = prepare_workspace();
        let mut active =
            datetime_anchor_command("2026-03-12T12:00:00Z", datetime_anchor_rule("id"));
        active["execute_when"] =
            serde_json::json!({"fact": "os", "equals": current_os_condition_value()});
        let mut skipped =
            datetime_anchor_command("2020-01-01T00:00:00Z", datetime_anchor_rule("id"));
        skipped["execute_when"] =
            serde_json::json!({"fact": "os", "equals": different_os_condition_value()});
        let mut entries = if active_first {
            vec![active, skipped]
        } else {
            vec![skipped, active]
        };
        entries.push(datetime_anchor_command(
            "2026-03-12T12:00:02Z",
            datetime_anchor_rule("use"),
        ));
        write_datetime_anchor_runbook(&dir, entries);
        let validation = run_in_dir(&["validate"], &dir);
        assert!(validation.status.success());
        let output = run_in_dir(&["run"], &dir);
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let readme = fs::read_to_string(dir.join("README.md")).unwrap();
        assert!(readme.contains("2077-04-27T11:34:58Z"));
    }
}

#[test]
fn datetime_anchor_unavailable_use_fails_even_without_consuming_matches() {
    for skipped_by in ["os", "start-at", "no-match"] {
        for consumer_matches in [false, true] {
            let dir = prepare_workspace();
            let mut declaration = datetime_anchor_command(
                if skipped_by == "no-match" {
                    "hello"
                } else {
                    "2026-03-12T12:00:00Z"
                },
                datetime_anchor_rule("id"),
            );
            if skipped_by == "os" {
                declaration["execute_when"] =
                    serde_json::json!({"fact": "os", "equals": different_os_condition_value()});
            }
            write_datetime_anchor_runbook(
                &dir,
                vec![
                    declaration,
                    datetime_anchor_command(
                        if consumer_matches {
                            "2026-03-12T12:00:01Z"
                        } else {
                            "hello"
                        },
                        datetime_anchor_rule("use"),
                    ),
                ],
            );
            let args = if skipped_by == "start-at" {
                vec!["run", "--start-at", "2"]
            } else {
                vec!["run"]
            };
            let output = run_in_dir(&args, &dir);
            assert_eq!(output.status.code(), Some(1));
            let stderr = String::from_utf8_lossy(&output.stderr);
            assert!(stderr.contains("unavailable anchor `timeline`"), "{stderr}");
            assert!(stderr.contains("output.rewrite[0]"));
            assert!(stderr.contains("Offending entry:"));
        }
    }
}

#[test]
fn datetime_anchor_start_at_skips_declarations_and_run_state_is_fresh() {
    let dir = prepare_workspace();
    write_datetime_anchor_runbook(
        &dir,
        vec![
            datetime_anchor_command("2020-01-01T00:00:00Z", datetime_anchor_rule("id")),
            datetime_anchor_command("2026-03-12T12:00:00Z", datetime_anchor_rule("id")),
            datetime_anchor_command("2026-03-12T12:00:02Z", datetime_anchor_rule("use")),
        ],
    );
    for _ in 0..2 {
        let output = run_in_dir(&["run", "--start-at", "2"], &dir);
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(
            fs::read_to_string(dir.join("README.md"))
                .unwrap()
                .contains("2077-04-27T11:34:58Z")
        );
    }
}

#[test]
fn datetime_anchor_capture_reprocessing_does_not_reserve_ids_again() {
    for stream in ["stdout", "stderr", "combined"] {
        let dir = prepare_workspace();
        let mut declaration = datetime_anchor_command("unused", datetime_anchor_rule("id"));
        declaration["commands"] = serde_json::json!([
            "printf '%s\\n' '2026-03-12T12:00:00Z'; printf '%s\\n' '2026-03-12T12:00:00Z' >&2"
        ]);
        declaration["output"]["stream"] = serde_json::json!(stream);
        declaration["capture"] = serde_json::json!([
            {"name": "out", "source": "stdout", "stage": "rewritten", "pattern": "2077-[^\\n]+"},
            {"name": "err", "source": "stderr", "stage": "rewritten", "pattern": "2077-[^\\n]+"}
        ]);
        write_datetime_anchor_runbook(
            &dir,
            vec![
                declaration,
                serde_json::json!({"type": "Markdown", "contents": ["Out: @{out}; Err: @{err}"]}),
                datetime_anchor_command("2026-03-12T12:00:02Z", datetime_anchor_rule("use")),
            ],
        );
        let output = run_in_dir(&["run"], &dir);
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let readme = fs::read_to_string(dir.join("README.md")).unwrap();
        assert!(readme.contains("Out: 2077-04-27T11:34:56Z"));
        assert!(readme.contains("Err: 2077-04-27T11:34:56Z"));
        assert!(readme.contains("2077-04-27T11:34:58Z"));
    }
}

#[test]
fn datetime_anchor_capture_can_use_anchor_from_another_rendered_stream() {
    let dir = prepare_workspace();
    write_datetime_anchor_runbook(
        &dir,
        vec![
            serde_json::json!({
                "type": "Command",
                "commands": ["printf '%s\\n' 'Thu, 12 Mar 2026 12:00:00 GMT' >&2; printf '%s\\n' '2026-03-12T12:00:02Z'"],
                "output": {"rewrite": [
                    {"type": "datetime_shift", "id": "timeline", "format": "rfc1123"},
                    {"type": "datetime_shift", "use": "timeline", "format": "rfc3339"}
                ]},
                "capture": [{"name": "timestamp", "source": "stdout", "stage": "rewritten", "pattern": "2077-[^\\n]+"}]
            }),
            serde_json::json!({"type": "Markdown", "contents": ["Captured: @{timestamp}"]}),
            datetime_anchor_command("2026-03-12T12:00:04Z", datetime_anchor_rule("use")),
        ],
    );
    let output = run_in_dir(&["run"], &dir);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let readme = fs::read_to_string(dir.join("README.md")).unwrap();
    assert!(readme.contains("Captured: 2077-04-27T11:34:58Z"));
    assert!(readme.contains("2077-04-27T11:35:00Z"));
}
