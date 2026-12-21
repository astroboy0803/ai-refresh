use super::*;
#[test]
fn shell_escape_prevents_injection_and_rejects_newlines() {
    let s = shell_escape_posix("/tmp/my 'repo' $(id); rm -rf /").unwrap();
    assert_eq!(s, "'/tmp/my '\\''repo'\\'' $(id); rm -rf /'");
    assert!(shell_escape_posix("bad\npath").is_err());
    assert!(shell_escape_posix("bad\0path").is_err())
}

#[test]
fn caller_context_matches_all_identifiers() {
    let c = CallerContext {
        origins: vec![],
        pids: [10, 20].into_iter().collect(),
        tmux_pane: Some("%2".into()),
        iterm_session: Some("w0t0p0:UUID-A".into()),
        tty: Some("/dev/ttys005".into()),
    };
    assert!(c.matches(HostKind::Tmux, "%2", None, 99));
    assert!(c.matches(HostKind::Iterm2, "UUID-A", None, 99));
    assert!(c.matches(HostKind::Iterm2, "other", Some("/dev/ttys005"), 99));
    assert!(c.matches(HostKind::Tmux, "other", None, 20));
    assert!(!c.matches(HostKind::Tmux, "other", Some("/dev/pts/9"), 99));
}

#[test]
fn synthetic_procfs_reads_tty_argv_cwd_exe_and_child_tree() {
    use std::{fs, os::unix::fs::symlink};
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let tty = "/dev/pts/77";
    let cwd = root.join("work");
    fs::create_dir(&cwd).unwrap();
    let exe = root.join("bin-codex");
    fs::write(&exe, b"fixture").unwrap();
    for (pid, ppid, args) in [
        (101, 1, "codex\0resume\0sess-7\0\0"),
        (102, 101, "node\0worker\0"),
    ] {
        let d = root.join(pid.to_string());
        fs::create_dir_all(d.join("fd")).unwrap();
        fs::write(d.join("cmdline"), args.as_bytes()).unwrap();
        fs::write(d.join("stat"),format!("{pid} (fixture) S {ppid} 101 101 34893 101 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0" )).unwrap();
        symlink(tty, d.join("fd/0")).unwrap();
        symlink(&cwd, d.join("cwd")).unwrap();
        symlink(format!("{} (deleted)", exe.display()), d.join("exe")).unwrap();
    }
    for (pid, text) in [
        (201, "bad"),
        (202, "1 (a) S"),
        (203, "1 (b) S x 1 1 1 1"),
        (204, "1 (c) Z 1 1 1 1 1"),
    ] {
        let dir = root.join(pid.to_string());
        fs::create_dir(&dir).unwrap();
        fs::write(dir.join("stat"), text).unwrap();
    }
    fs::create_dir(root.join("205")).unwrap();
    let got = ProcInspector { root: root.into() }
        .inspect_root(tty)
        .unwrap();
    assert_eq!(got.len(), 2);
    let main = got.iter().find(|p| p.pid == 101).unwrap();
    assert_eq!(main.argv, vec!["codex", "resume", "sess-7", ""]);
    assert_eq!(main.cwd.as_deref(), Some(cwd.to_str().unwrap()));
    assert_eq!(main.exe.as_deref(), Some(exe.to_str().unwrap()));
    assert!(main.foreground && main.exe_deleted);
    assert_eq!(main.active_children, vec![102]);
}
struct Synthetic(Vec<ProcessInfo>);
impl ProcessInspector for Synthetic {
    fn inspect_tty(&self, tty: &str) -> io::Result<Vec<ProcessInfo>> {
        Ok(self.0.iter().filter(|p| p.tty == tty).cloned().collect())
    }
    fn is_alive(&self, pid: u32) -> bool {
        self.0.iter().any(|p| p.pid == pid)
    }
}
struct Runner;
impl CommandRunner for Runner {
    fn run(&self, cmd: &str, args: &[String]) -> io::Result<Output> {
        use std::os::unix::process::ExitStatusExt;
        let stdout = match cmd {
            "/bin/ps" => b"bad\n1 0 1 1 mock Z\nx y 1 1 mock S\n10 1 10 10 mock S".to_vec(),
            "/usr/sbin/lsof" => b"p43\0\nfcwd\0n/work dir\0\n".to_vec(),
            "/usr/bin/osascript" => match args.last().unwrap().as_str() {
                "" => b"A\t/dev/ttys001\t0\nB\t/dev/ttys002\t0\n".to_vec(),
                "A" => b"first\nsecond".to_vec(),
                _ => panic!(),
            },
            _ => panic!(),
        };
        Ok(Output {
            status: std::process::ExitStatus::from_raw(0),
            stdout,
            stderr: vec![],
        })
    }
}
#[test]
fn mac_boundaries() {
    let mut raw = 4i32.to_ne_bytes().to_vec();
    raw.extend_from_slice(b"/bin/codex\0\0codex\0resume\0a b\0\0ENV=test\0");
    assert_eq!(
        process::mac_args(&raw).unwrap(),
        ["codex", "resume", "a b", ""]
    );
    assert!(process::mac_args(&raw[..15]).is_none());
}
#[test]
fn foreground_inventory() {
    let host = Iterm2Host {
        runner: Box::new(Runner),
    };
    let sessions = host.query("").unwrap();
    assert_eq!(host.query("A").unwrap(), "first\nsecond");
    let ps="42 1 42 43 ttys001 S\n43 42 43 43 ttys001 S+\n44 42 44 43 ttys001 S\n45 1 45 45 ttys002 S+\n46 45 45 45 ttys002 S+";
    let mut rows = vec![];
    for tty in ["/dev/ttys001", "/dev/ttys002"] {
        rows.extend(process::mac_table(
            ps,
            tty,
            |pid| {
                let path = match pid {
                    42 => "/bin/zsh",
                    43 => "/opt/homebrew/Caskroom/claude-code@latest/2.1.348/claude",
                    45 => "/bin/tmux",
                    _ => "/bin/codex",
                };
                Some(process::MacImage::verified(
                    path.into(),
                    vec![path.into(), "--resume".into(), "sess".into()],
                ))
            },
            &Runner,
        ))
    }
    let mut table = Synthetic(rows);
    let caller = CallerContext {
        pids: [42].into_iter().collect(),
        ..Default::default()
    };
    let direct = inventory(HostKind::Iterm2, &sessions, &table, &caller).unwrap();
    assert_eq!(direct.len(), 1);
    let d = &direct[0];
    assert_eq!(
        (d.pid, d.target_id.as_str(), d.tty.as_str()),
        (43, "A", "/dev/ttys001")
    );
    assert_eq!(d.cwd.as_deref(), Some("/work dir"));
    assert_eq!(d.loaded_version.as_deref(), Some("2.1.348"));
    assert_eq!(d.argv[2], "sess");
    let panes = "%2\t/dev/ttys001\t42\n%2\t/dev/ttys001\t42";
    let tmux = inventory(HostKind::Tmux, panes, &table, &caller).unwrap();
    assert_eq!(tmux.len(), 1);
    assert!(tmux[0].caller);
    assert_eq!(tmux[0].pid, 43);
    table.0[2].foreground = true;
    assert!(inventory(HostKind::Tmux, panes, &table, &caller)
        .unwrap()
        .is_empty());
}
#[test]
fn tmux_binding_rejects_broadcast_and_wrong_device() {
    struct Tmux(&'static str);
    impl CommandRunner for Tmux {
        fn run(&self, program: &str, args: &[String]) -> io::Result<Output> {
            use std::os::unix::process::ExitStatusExt;
            assert_eq!(program, "tmux");
            assert_eq!(args[0], "display-message");
            Ok(Output {
                status: std::process::ExitStatus::from_raw(0),
                stdout: format!("%3\t/dev/pts/1\t{}\t0\t0\n", self.0).into_bytes(),
                stderr: vec![],
            })
        }
    }
    for state in ["on", "off", ""] {
        let host = TmuxHost {
            runner: Box::new(Tmux(state)),
        };
        assert_eq!(host.bound("%3", "/dev/pts/1"), state == "off");
        assert!(!host.bound("%3", "/dev/pts/2"));
    }
}

struct TerminalFixture(bool);
impl CommandRunner for TerminalFixture {
    fn supports_iterm(&self) -> bool {
        true
    }
    #[cfg(target_os = "linux")]
    fn stat(&self, pid: u32) -> io::Result<String> {
        Ok(format!("1 (fixture) S {}", if pid == 17 { 1 } else { 17 }))
    }
    fn run(&self, program: &str, args: &[String]) -> io::Result<Output> {
        use std::os::unix::process::ExitStatusExt;
        let result = match program {
            "/bin/ps" => "42 1 42 42 mock S+ /bin/bash",
            "ps" => {
                if args.last().unwrap() == "17" {
                    "1"
                } else {
                    "17"
                }
            }
            "tmux" => match args[0].as_str() {
                "display-message" => "%1\t/dev/mock\toff\t0\t0",
                "list-panes" => "invalid\n%2\tbad\t42\n%3\tbad\tx",
                "capture-pane" => "screen",
                "send-keys" => {
                    assert_eq!(&args[3..5], ["-l", "--"]);
                    assert_eq!(args[10], "Enter");
                    ""
                }
                _ => panic!(),
            },
            "/usr/bin/osascript" => match args.len() {
                5 => {
                    assert_eq!(&args[2..], ["/dev/mock", "resume", "A"]);
                    "sent\n"
                }
                _ if args.last().unwrap().is_empty() => "A\t/dev/mock\t0\n",
                _ => "screen",
            },
            _ => panic!(),
        };
        Ok(Output {
            status: std::process::ExitStatus::from_raw(if self.0 { 0 } else { 256 }),
            stdout: result.as_bytes().to_vec(),
            stderr: vec![],
        })
    }
}
#[test]
fn terminal_transport() {
    assert!(CallerContext::from_runner(&TerminalFixture(true))
        .pids
        .contains(&17));
    for ok in [true, false] {
        let t = TmuxHost {
            runner: Box::new(TerminalFixture(ok)),
        };
        assert_eq!(t.list().is_ok(), ok);
        let round = Round::default();
        assert_eq!(t.scan(&round).is_ok(), ok);
        assert_eq!(t.capture("%1").is_ok(), ok);
        assert_eq!(t.send_command("%1", "resume").is_ok(), ok);
        assert_eq!(t.deliver("%1", "/dev/mock", "/exit", true).is_ok(), ok);
        assert!(t.send_keys("%1", "a\nb").is_err());
        let i = Iterm2Host {
            runner: Box::new(TerminalFixture(ok)),
        };
        assert_eq!(i.kind(), HostKind::Iterm2);
        #[cfg(target_os = "macos")]
        assert_eq!(i.scan(&round).is_ok(), ok);
        if !ok {
            assert!(i.list().is_err());
        }
        assert_eq!(i.bound("A", "/dev/mock"), ok);
        assert_eq!(i.capture("A").is_ok(), ok);
        assert!(i.capture("").is_err());
        assert!(i.send_keys("A", "resume").is_err());
        assert!(i.send_command("A", "resume").is_err());
        assert_eq!(i.deliver("A", "/dev/mock", "resume", false).is_ok(), ok);
        assert!(i.deliver("A", "/dev/mock", "\n", false).is_err());
    }
}
#[test]
fn node_wrappers() {
    let mut row = process::mac_table(
        "1 0 1 1 mock S",
        "mock",
        |_| Some(process::MacImage::verified("/bin/node".into(), vec![])),
        &Runner,
    )
    .pop()
    .unwrap();
    for (script, expected) in [
        ("codex.js", "codex"),
        ("cli.js", ""),
        ("/@anthropic-ai/claude-code/cli.js", "claude"),
        ("claude", "claude"),
        ("agy.js", "agy"),
    ] {
        row.argv = vec!["node".into(), script.into()];
        assert_eq!(
            tool_name(&row).map(|t| t.name()).unwrap_or_default(),
            expected
        );
    }
}
#[test]
fn mock_mac_process_snapshot() {
    let rows = process::inspect_mac("/dev/mock", &Runner, |pid| {
        assert_eq!(pid, 10);
        process::read_image(|bytes, path| {
            path[..6].copy_from_slice(b"/x/agy");
            let payload = b"/x/agy\0\0agy\0ENV=ignored\0";
            bytes[..4].copy_from_slice(&1i32.to_ne_bytes());
            bytes[4..4 + payload.len()].copy_from_slice(payload);
            Some(4 + payload.len())
        })
    })
    .unwrap();
    assert_eq!(rows[0].argv, ["agy"]);
    assert_eq!(rows[0].exe.as_deref(), Some("/x/agy"));
    assert!(process::mac_args(&0i32.to_ne_bytes()).is_none());
    assert!(process::read_image(|_, _| Some(usize::MAX)).is_none());
    assert!(!ProcInspector::system().is_alive(u32::MAX));
}
#[test]
fn malformed_iterm_rows() {
    struct Malformed;
    impl CommandRunner for Malformed {
        fn supports_iterm(&self) -> bool {
            true
        }
        fn run(&self, program: &str, _: &[String]) -> io::Result<Output> {
            use std::os::unix::process::ExitStatusExt;
            Ok(Output {
                status: std::process::ExitStatus::from_raw(0),
                stdout: if program == "ps" {
                    b"1".to_vec()
                } else {
                    b"invalid".to_vec()
                },
                stderr: vec![],
            })
        }
        #[cfg(target_os = "linux")]
        fn stat(&self, _: u32) -> io::Result<String> {
            Ok("2 (mock) S 1".into())
        }
    }
    let host = Iterm2Host {
        runner: Box::new(Malformed),
    };
    assert!(host.list().unwrap().is_empty());
    assert_eq!(sanitize("a\nb"), "ab");
    assert!(SystemRunner
        .run("/nonexistent-ai-refresh-mock", &[])
        .is_err());
}

#[test]
fn process_failures_are_closed() {
    #[cfg(target_os = "macos")]
    assert!(process::mac_image(i32::MAX as u32).is_none());
    struct Failed;
    impl CommandRunner for Failed {
        fn run(&self, p: &str, _: &[String]) -> io::Result<Output> {
            use std::os::unix::process::ExitStatusExt;
            assert_eq!(p, "/bin/ps");
            Ok(Output {
                status: std::process::ExitStatus::from_raw(256),
                stdout: vec![],
                stderr: vec![],
            })
        }
    }
    assert!(process::inspect_mac("mock", &Failed, |_| panic!()).is_err());
    assert!(Round::default()
        .mac_inventory(HostKind::Tmux, "", &Failed, |_| panic!())
        .is_err());
    assert!(process::read_image(|_, _| None).is_none());
    assert!(process::read_image(|_, path| {
        path[0] = 255;
        Some(0)
    })
    .is_none());
}
#[test]
fn cask_target_binary() {
    let rows = process::mac_table(
        "10 1 10 10 mock S",
        "mock",
        |_| {
            Some(process::MacImage::verified(
                "/opt/homebrew/Caskroom/codex/1.9.0/codex-aarch64-apple-darwin".into(),
                vec!["codex".into()],
            ))
        },
        &Runner,
    );
    assert_eq!(tool_name(&rows[0]), Some(crate::model::ToolKind::Codex));
    assert_eq!(rows[0].loaded_version.as_deref(), Some("1.9.0"));
}

#[test]
fn pid_bound_session_evidence() {
    use crate::model::PidBinding::*;
    let home = std::path::Path::new("/home/test");
    let id = "12345678-1234-1234-1234-123456789abc";
    let lock = format!("/home/test/.codex/thread-writer-locks/{id}.lock");
    let db = format!("/home/test/.gemini/antigravity-cli/conversations/{id}.db");
    let binding =
        |tool: &str, paths: &[&str]| process::pid_binding(home, tool, paths.iter().copied());
    assert_eq!(binding("codex", &[&lock, &lock]), Unique(id.into()));
    assert_eq!(binding("agy", &[&db]), Unique(id.into()));
    assert_eq!(
        binding("codex", &[&lock, &lock.replace("abc", "def")]),
        Ambiguous
    );
    assert_eq!(
        binding("codex", &[&db, &lock.replace("/home/test", "/other")]),
        Missing
    );
    assert_eq!(binding("agy", &[&db.replace(id, "invalid")]), Ambiguous);
    assert_eq!(binding("claude", &[&lock]), Missing);
}

#[test]
fn proxy_origin_must_match_exact_identity() {
    use crate::model::{PidBinding::*, ToolKind::*};
    let id = "12345678-1234-1234-1234-123456789abc";
    let c = CallerContext {
        origins: vec![(Codex, id.into())],
        ..Default::default()
    };
    assert!(c.agent_matches(Codex, &Unique(id.into()), &["codex".into()]));
    assert!(c.agent_matches(
        Codex,
        &Missing,
        &["codex".into(), "resume".into(), id.into()]
    ));
    assert!(!c.agent_matches(Agy, &Unique(id.into()), &[]));
    assert!(!c.agent_matches(Codex, &Unique("other".into()), &[]));
    assert!(!c.agent_matches(Codex, &Ambiguous, &[]));
}
#[test]
fn claude_pid_record_requires_same_process_birth_and_directory() {
    use crate::model::PidBinding::*;
    use std::fs;
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    fs::create_dir_all(root.join(".claude/sessions")).unwrap();
    let id = "12345678-1234-1234-1234-123456789abc";
    fs::write(
        root.join(".claude/sessions/43.json"),
        serde_json::json!({"sessionId":id,"pid":43,"cwd":"/work","startedAt":1000500}).to_string(),
    )
    .unwrap();
    fs::write(root.join("stat"), "btime 1000\n").unwrap();
    let birth = process::linux_start(root, &["0"; 20]);
    assert_eq!(
        process::claude_session(root, 43, Some("/work"), birth),
        Unique(id.into())
    );
    for (cwd, stamp) in [("/other", birth), ("/work", Some(1000600)), ("/work", None)] {
        assert_eq!(process::claude_session(root, 43, Some(cwd), stamp), Missing);
    }
    assert_eq!(
        process::claude_session(root, 44, Some("/work"), birth),
        Missing
    );
}

#[test]
fn batch_query_scales_by_round_not_panes() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    struct Batch {
        ps: AtomicUsize,
        details: AtomicUsize,
    }
    impl CommandRunner for Batch {
        fn run(&self, p: &str, args: &[String]) -> io::Result<Output> {
            use std::os::unix::process::ExitStatusExt;
            let mut text = String::new();
            match p {
                "/bin/ps" => {
                    self.ps.fetch_add(1, Ordering::SeqCst);
                    for i in 100..135 {
                        let name = if i < 121 { "codex" } else { "bash" };
                        text += &format!(
                            "{i} 1 {i} {i} tty{i} S+ /bin/{name}\n{} {i} 1 {i} tty{i} S\n",
                            i + 100
                        )
                    }
                }
                "/usr/sbin/lsof" => {
                    self.details.fetch_add(1, Ordering::SeqCst);
                    let ids = &args[args.iter().position(|a| a == "-p").unwrap() + 1];
                    assert_eq!(ids.split(',').count(), 21);
                    for id in ids.split(',') {
                        assert!(id.parse::<u32>().unwrap() < 121);
                        text += &format!("p{id}\0\nfcwd\0n/work{id}\0\n")
                    }
                }
                _ => panic!(),
            }
            std::thread::sleep(std::time::Duration::from_millis(15));
            Ok(Output {
                status: std::process::ExitStatus::from_raw(0),
                stdout: text.into_bytes(),
                stderr: vec![],
            })
        }
    }
    let runner = Batch {
        ps: 0.into(),
        details: 0.into(),
    };
    let lines = (100..135)
        .map(|i| format!("%{i}\t/dev/tty{i}\t{i}\tfixture:0.{i}"))
        .collect::<Vec<_>>()
        .join("\n");
    let round = Round::default();
    let start = std::time::Instant::now();
    let rows = round
        .mac_inventory(HostKind::Tmux, &lines, &runner, |pid| {
            assert!(pid < 121);
            let name = "codex";
            Some(process::MacImage::verified(
                format!("/bin/{name}"),
                vec![name.into()],
            ))
        })
        .unwrap();
    assert_eq!(rows.len(), 21);
    assert_eq!(rows[0].location.as_deref(), Some("fixture:0.100"));
    assert_eq!(rows[0].cwd.as_deref(), Some("/work100"));
    assert!(round
        .mac_inventory(HostKind::Iterm2, "x\t/dev/tty134\t0", &runner, |_| None)
        .unwrap()
        .is_empty());
    assert_eq!(runner.ps.load(Ordering::SeqCst), 1);
    assert_eq!(runner.details.load(Ordering::SeqCst), 1);
    eprintln!("synthetic 35 panes/21 targets: {:?}", start.elapsed());
}

#[test]
fn mac_missing_image_stays_visible_without_executable() {
    let raw = b"/opt/Caskroom/codex/1.2.3/codex-aarch64-apple-darwin\0\0codex\0resume\0fixture\0";
    let ps="100 1 100 101 mock1 S /bin/zsh\n101 100 101 101 mock1 S+ ??\n102 1 102 102 mock2 S+ /bin/agy (deleted)\n103 1 103 103 mock3 S+ codex-helper\n104 1 104 105 mock4 S claude\n105 1 105 105 mock4 S+ /bin/bash\n106 1 106 106 mock5 S+ (claude)\n107 1 107 107 mock6 S+ /bin/codex";
    let rows = process::mac_rows(
        ps,
        &(1..=6)
            .map(|n| format!("/dev/mock{n}"))
            .collect::<Vec<_>>()
            .iter()
            .map(String::as_str)
            .collect(),
        |pid| {
            if pid == 107 {
                return Some(process::MacImage::verified(
                    "/bin/bash".into(),
                    vec!["bash".into()],
                ));
            }
            if pid != 101 {
                return None;
            }
            process::read_image(|bytes, _| {
                bytes[..4].copy_from_slice(&3i32.to_ne_bytes());
                bytes[4..4 + raw.len()].copy_from_slice(raw);
                Some(4 + raw.len())
            })
        },
        &Runner,
        false,
    );
    let panes="%1\t/dev/mock1\t100\n%2\t/dev/mock2\t102\n%3\t/dev/mock3\t103\n%4\t/dev/mock4\t104\n%5\t/dev/mock5\t106\n%6\t/dev/mock6\t107";
    let caller = CallerContext::with_pids(Default::default());
    let table = Table(rows);
    for host in [HostKind::Tmux, HostKind::Iterm2] {
        let got = inventory(host, panes, &table, &caller).unwrap();
        assert_eq!(
            got.iter().map(|d| d.tool).collect::<Vec<_>>(),
            [ToolKind::Codex, ToolKind::Agy, ToolKind::Claude]
        );
        assert!(got
            .iter()
            .all(|d| d.exe_path.is_none() && d.loaded_version.is_none()));
        assert_eq!(got[0].argv, ["codex", "resume", "fixture"]);
        assert!(got[1].argv.is_empty());
    }
}

#[test]
fn mixed_mac_inventory_lists_all_foreground_tools() {
    let mut ps = String::new();
    let mut panes = String::new();
    let mut devices = vec![];
    for n in 0..31 {
        let root = 1000 + n;
        let pid = 2000 + n;
        let name = if n % 2 == 0 { "codex" } else { "agy" };
        ps+=&format!("{root} 1 {root} {pid} fake{n} S /bin/zsh\n{pid} {root} {pid} {pid} fake{n} S+ {name}\n");
        panes += &format!("%{n}\t/dev/fake{n}\t{root}\twork:0.{n}\n");
        devices.push(format!("/dev/fake{n}"));
    }
    let ttys = devices.iter().map(String::as_str).collect();
    let rows = process::mac_rows(
        &ps,
        &ttys,
        |pid| {
            assert!(pid >= 2000);
            let name = if pid % 2 == 0 { "codex" } else { "agy" };
            (pid < 2010)
                .then(|| process::MacImage::verified(format!("/bin/{name}"), vec![name.into()]))
        },
        &Runner,
        false,
    );
    let all = inventory(
        HostKind::Tmux,
        &panes,
        &Table(rows),
        &CallerContext::with_pids(Default::default()),
    )
    .unwrap();
    assert_eq!(all.len(), 31);
    assert_eq!(all.iter().filter(|d| d.exe_path.is_none()).count(), 21);
    let fresh = process::mac_table(&ps, "fake20", |_| None, &Runner);
    assert!(fresh
        .iter()
        .all(|p| p.exe.is_none() && p.tool_hint.is_none()));
}
