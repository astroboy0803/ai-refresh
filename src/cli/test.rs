use super::*;
fn fixture(mode: RunMode) -> RefreshReport {
    let mut r = RefreshReport {
        schema_version: 1,
        mode,
        target_tools: ToolKind::all().to_vec(),
        tools: vec![],
        instances: vec![],
        summary: Default::default(),
        warnings: vec!["測試\x1b[0m".into()],
    };
    for tool in ToolKind::all() {
        r.tools.push(ToolVersionSummary {
            tool,
            before: Some("2.1.288".into()),
            after: None,
            binary_path: None,
            update_succeeded: None,
            error: None,
        });
    }
    for (j, state) in [
        SessionState::Idle,
        SessionState::Busy,
        SessionState::AwaitingApproval,
        SessionState::Unknown,
    ]
    .into_iter()
    .enumerate()
    {
        r.instances.push(InstanceOutcome {
            location: (j == 0).then(|| "開發環境測試超長名稱:1.0".into()),
            id_source: None,
            host: if j == 0 {
                HostKind::Tmux
            } else {
                HostKind::Iterm2
            },
            target_id: if j == 0 {
                "%70".into()
            } else {
                format!("12345678-0000-0000-0000-00000000000{j}")
            },
            pid: j as u32,
            tool: ToolKind::Claude,
            state,
            action: InstanceAction::Inspected,
            version_before: Some("2.1.288".into()),
            version_after: None,
            new_pid: None,
            diagnostic: Some("模擬\r診斷".into()),
            manual_recovery_command: None,
        });
    }
    r.recompute_counts();
    r
}
#[test]
fn small_tty() {
    let r = fixture(RunMode::Status);
    let mut opts = DisplayOptions {
        format: Format::Text,
        verbose: false,
        quiet: false,
        reload: false,
    };
    for cols in [63, 80, 140] {
        let mut out = vec![];
        table(&r, opts, &mut out, Duration::from_secs(1), cols);
        let s = String::from_utf8(out).unwrap();
        assert!(
            s.lines()
                .all(|l| width(l) <= cols && !l.chars().any(char::is_control)),
            "{s}"
        );
        if cols == 63 {
            assert!(
                s.lines().count() <= 13
                    && s.contains("%70")
                    && s.contains("開發")
                    && s.contains("安裝")
            );
            let ids: std::collections::HashSet<_> = s
                .lines()
                .filter(|l| l.starts_with("iT"))
                .map(|s| s.split_whitespace().next().unwrap())
                .collect();
            assert_eq!(ids.len(), 3, "{s}");
        }
    }
    opts.verbose = true;
    let mut out = vec![];
    table(&r, opts, &mut out, Duration::ZERO, 63);
    let s = String::from_utf8(out).unwrap();
    assert!(
        s.contains(&r.instances[1].target_id)
            && s.contains("開發環境測試超長名稱:1.0")
            && !s.contains(['\r', '\x1b'])
    );
}
#[test]
fn interactive_modes() {
    for args in [
        "--status",
        "--status --quiet",
        "--status --verbose --format json",
        "--status --verbose",
        "--reload --wait",
        "--dry-run --reload",
        "--wait",
        "--reload",
    ] {
        let (mut o, mut e) = (vec![], vec![]);
        let code = run_interactive(
            std::iter::once("ai-refresh")
                .chain(args.split_whitespace())
                .map(Into::into),
            |r| {
                assert_eq!(r.status_timeout, args.contains("--status").then_some(30));
                phase("查詢");
                phase("查詢");
                if args == "--status" {
                    std::thread::sleep(Duration::from_millis(1100));
                }
                Ok(fixture(r.mode))
            },
            &mut o,
            &mut e,
            true,
        );
        assert_eq!(code, 0);
        assert!(!o.contains(&27));
        if args == "--status --verbose" {
            assert!(String::from_utf8_lossy(&o).contains("秒  查詢"));
        }
        if args.contains("json") {
            let v: serde_json::Value = serde_json::from_slice(&o).unwrap();
            assert_eq!(v["schema_version"], 1);
            assert!(e.is_empty())
        } else if args.contains("quiet") {
            assert!(e.is_empty())
        } else {
            let s = String::from_utf8(e).unwrap();
            assert!(s.ends_with("\r\x1b[2K") && s.contains("0 秒"));
            if args == "--status" {
                assert!(s.contains("查詢  1 秒"));
            }
        }
    }
    for args in [
        "--timeout 30",
        "--status --timeout 0",
        "--status --timeout 3601",
        "--status --reload",
        "--quiet --verbose",
        "--dry-run --wait",
    ] {
        assert_eq!(
            run_with_args(
                std::iter::once("ai-refresh")
                    .chain(args.split_whitespace())
                    .map(Into::into),
                |_| panic!(),
                &mut vec![],
                &mut vec![]
            ),
            2
        );
    }
}

#[test]
fn isolated_pty_dimensions() {
    use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
    let (mut master, mut slave) = (-1, -1);
    let mut size = libc::winsize {
        ws_row: 13,
        ws_col: 63,
        ws_xpixel: 0,
        ws_ypixel: 0,
    };
    // Only the newly allocated pair is used. Neither descriptor replaces the test runner's terminal.
    let (_master, slave) = unsafe {
        assert_eq!(
            libc::openpty(
                &mut master,
                &mut slave,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                &mut size
            ),
            0
        );
        (OwnedFd::from_raw_fd(master), OwnedFd::from_raw_fd(slave))
    };
    assert_eq!(columns(slave.as_raw_fd()), 63);
    assert_eq!(columns(-1), usize::MAX);
}

#[test]
fn narrow_rows_remain_one_line_per_instance() {
    let mut r = fixture(RunMode::Status);
    r.warnings = vec!["caller unresolved; specify --protect-pane %NUMBER".into()];
    let base = r.instances[1].clone();
    for n in 4..21 {
        r.instances.push(InstanceOutcome {
            target_id: format!("00000000-0000-0000-{n:04}-0123456789ab"),
            action: InstanceAction::Skipped(SkipReason::Caller),
            ..base.clone()
        });
    }
    r.recompute_counts();
    let mut out = vec![];
    table(
        &r,
        DisplayOptions {
            format: Format::Text,
            quiet: false,
            verbose: false,
            reload: false,
        },
        &mut out,
        Duration::from_secs(30),
        63,
    );
    let text = String::from_utf8(out).unwrap();
    assert!(text.lines().all(|l| width(l) <= 63), "{text}");
    assert_eq!(
        text.lines()
            .filter(|l| l.contains("claude") && !l.contains("安裝") && !l.contains("agy"))
            .count(),
        21
    );
    assert_eq!(
        text.lines()
            .filter(|l| l.starts_with("iT"))
            .map(|l| l.split_whitespace().next().unwrap())
            .collect::<std::collections::HashSet<_>>()
            .len(),
        20
    );
}
