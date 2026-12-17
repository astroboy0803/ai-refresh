use std::{fs, process::Command};
fn cli(args: &[&str]) -> std::process::Output {
    let tmp = tempfile::tempdir().unwrap();
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_ai-refresh"));
    cmd.env_clear()
        .current_dir(tmp.path())
        .env("HOME", tmp.path())
        .env("PATH", tmp.path())
        .env("TMPDIR", tmp.path());
    if let Some(profile) = std::env::var_os("LLVM_PROFILE_FILE") {
        cmd.env("LLVM_PROFILE_FILE", profile);
    }
    cmd.args(args).output().unwrap()
}
#[test]
fn help_uses_stdout() {
    for flag in ["--help", "-h"] {
        let output = cli(&[flag]);
        assert_eq!(output.status.code(), Some(0));
        assert!(output.stderr.is_empty());
        assert!(String::from_utf8(output.stdout)
            .unwrap()
            .contains("Usage: ai-refresh"));
    }
}
#[test]
fn version_uses_stdout() {
    for flag in ["--version", "-V"] {
        let output = cli(&[flag]);
        assert_eq!(output.status.code(), Some(0));
        assert!(output.stderr.is_empty());
        assert_eq!(
            output.stdout,
            concat!("ai-refresh ", env!("CARGO_PKG_VERSION"), "\n").as_bytes()
        );
    }
}
#[test]
fn invalid_cli_stops_before_discovery() {
    for args in [
        vec!["--status", "--wait"],
        vec!["--invalid"],
        vec!["unknown"],
    ] {
        let output = cli(&args);
        assert_eq!(output.status.code(), Some(2));
        assert!(output.stdout.is_empty());
        assert!(!output.stderr.is_empty());
    }
}
#[test]
fn gate_scans_nested_sources() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    fs::create_dir_all(root.join("config")).unwrap();
    fs::create_dir_all(root.join("src/a")).unwrap();
    fs::write(
        root.join("config/coverage.toml"),
        "source='src'\nreport='report.json'\nminimum_line_coverage=90.0",
    )
    .unwrap();
    fs::write(root.join("src/a/test.rs"), "").unwrap();
    fs::write(root.join("src/a/x.rs"), "").unwrap();
    fs::write(root.join("report.json"),r#"{"data":[{"files":[{"filename":"src/a/x.rs","summary":{"lines":{"count":10,"covered":9}}}]}]}"#).unwrap();
    let run = || {
        Command::new(env!("CARGO_BIN_EXE_coverage-gate"))
            .current_dir(root)
            .output()
            .unwrap()
    };
    assert!(run().status.success());
    fs::write(root.join("src/main.rs"), "").unwrap();
    let failed = run();
    assert!(!failed.status.success());
    assert!(String::from_utf8(failed.stdout)
        .unwrap()
        .contains("0.00% src/main.rs"));
}

fn script(path: &std::path::Path, body: &str) {
    use std::os::unix::fs::PermissionsExt;
    fs::write(path, format!("#!/bin/sh\nset -eu\n{body}\n")).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o700)).unwrap();
}
#[test]
fn sysroot_coverage_pipeline() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().canonicalize().unwrap();
    let bin = root.join("lib/rustlib/mock/bin");
    fs::create_dir_all(&bin).unwrap();
    fs::create_dir(root.join("config")).unwrap();
    fs::write(
        root.join("config/coverage.toml"),
        include_str!("../config/coverage.toml"),
    )
    .unwrap();
    script(
        &root.join("rustc"),
        r#"if [ "$1" = "--print" ]; then pwd; else echo "host: mock"; echo "LLVM version: 99"; fi"#,
    );
    script(
        &root.join("cargo"),
        r#"
 [ "$RUSTFLAGS" = "-C instrument-coverage" ]
 [ "$*" = "test --locked --offline --message-format=json" ]
 [ ! -e "$LLVM_PROFILE_FILE" ]
 : > "$LLVM_PROFILE_FILE"
 echo '{"reason":"compiler-artifact","profile":{"test":true},"executable":"mock-test"}'
 "#,
    );
    script(
        &bin.join("llvm-profdata"),
        r#"if [ "$1" = "--version" ]; then echo 99-rust-fixture; else [ "$1" = merge ] && [ "$#" = 5 ] && [ -f "$5" ] && : > "$4"; fi"#,
    );
    script(
        &bin.join("llvm-cov"),
        r#"if [ "$1" = "--version" ]; then echo 99-rust-fixture; else [ -f "$3" ] && [ "$4" = -object ] && [ "$5" = mock-test ] && echo '{}'; fi"#,
    );
    let mut run = Command::new(env!("CARGO_BIN_EXE_coverage-run"));
    run.current_dir(&root).env("PATH", &root);
    let report = root.join("target/llvm-cov.json");
    for _ in 0..2 {
        assert!(run.status().unwrap().success());
        assert_eq!(fs::read_to_string(&report).unwrap(), "{}\n");
    }
    script(&root.join("cargo"), "exit 1");
    assert!(!run.output().unwrap().status.success());
    assert!(!report.exists());
}
