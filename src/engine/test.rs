use super::*;
use crate::host::{ProcessInfo, TerminalHost};
use std::{
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
struct FakeHost {
    events: Arc<Mutex<Vec<String>>>,
    screen: String,
}
impl TerminalHost for FakeHost {
    fn kind(&self) -> HostKind {
        HostKind::Tmux
    }
    fn list(&self) -> io::Result<Vec<DiscoveredInstance>> {
        Ok(vec![DiscoveredInstance {
            location: Some("fixture:1.2".into()),
            binding: Default::default(),
            tty: "/dev/pts/1".into(),
            loaded_version: None,
            has_children: false,
            exe_deleted: false,
            host: HostKind::Tmux,
            target_id: "%fake".into(),
            tool: ToolKind::Codex,
            pid: 10,
            cwd: Some("/work".into()),
            exe_path: Some("/fake/codex".into()),
            argv: vec!["codex".into(), "resume".into(), "session-x".into()],
            screen: self.screen.clone(),
            caller: false,
        }])
    }
    fn capture(&self, _: &str) -> io::Result<String> {
        Ok(self.screen.clone())
    }
    fn send_keys(&self, _: &str, k: &str) -> io::Result<()> {
        self.events.lock().unwrap().push(format!("key:{k}"));
        Ok(())
    }
    fn send_command(&self, _: &str, c: &str) -> io::Result<()> {
        self.events.lock().unwrap().push(format!("cmd:{c}"));
        Ok(())
    }
}
struct FakeUpdater {
    events: Arc<Mutex<Vec<String>>>,
    version: Mutex<u8>,
}
impl UpdateExecutor for FakeUpdater {
    fn requires_caller(&self) -> bool {
        false
    }
    fn installed(&self, tool: ToolKind) -> io::Result<(String, String)> {
        if tool == ToolKind::Agy {
            thread::sleep(Duration::from_millis(1800));
        }
        let v = *self.version.lock().unwrap();
        Ok((format!("0.{v}"), format!("/fake/codex-{v}")))
    }
    fn update(&self, _: ToolKind) -> io::Result<()> {
        self.events.lock().unwrap().push("update".into());
        *self.version.lock().unwrap() = 2;
        Ok(())
    }
    fn executable(&self, _: &str) -> bool {
        true
    }
}
struct FakeProc {
    alive: Mutex<Vec<u32>>,
}
impl ProcessInspector for FakeProc {
    fn inspect_tty(&self, _: &str) -> io::Result<Vec<ProcessInfo>> {
        Ok(vec![ProcessInfo {
            tool_hint: None,
            binding: Default::default(),
            foreground: true,
            pid: 10,
            ppid: 1,
            tty: "%fake".into(),
            argv: vec![],
            cwd: Some("/work".into()),
            exe: Some("/fake/codex-2".into()),
            active_children: vec![],
            exe_deleted: false,
            loaded_version: None,
        }])
    }
    fn is_alive(&self, p: u32) -> bool {
        self.alive.lock().unwrap().contains(&p)
    }
}
struct FakeClock(Mutex<Instant>);
impl Clock for FakeClock {
    fn sleep(&self, d: Duration) {
        *self.0.lock().unwrap() += d;
    }
    fn now(&self) -> Instant {
        *self.0.lock().unwrap()
    }
}
fn clock() -> Box<dyn Clock> {
    Box::new(FakeClock(Mutex::new(Instant::now())))
}
static LOCK_ENV: Mutex<()> = Mutex::new(());
struct IsolatedLock {
    _guard: std::sync::MutexGuard<'static, ()>,
    _dir: tempfile::TempDir,
    previous: Option<std::ffi::OsString>,
}
impl Drop for IsolatedLock {
    fn drop(&mut self) {
        match &self.previous {
            Some(path) => std::env::set_var("AI_REFRESH_LOCK", path),
            None => std::env::remove_var("AI_REFRESH_LOCK"),
        }
    }
}
fn isolate_lock() -> IsolatedLock {
    let guard = LOCK_ENV.lock().unwrap_or_else(|e| e.into_inner());
    let dir = tempfile::tempdir().unwrap();
    let previous = std::env::var_os("AI_REFRESH_LOCK");
    std::env::set_var("AI_REFRESH_LOCK", dir.path().join("lock"));
    IsolatedLock {
        _guard: guard,
        _dir: dir,
        previous,
    }
}
#[test]
fn restart_is_refused_without_proven_shell_ownership() {
    let _lock = isolate_lock();
    let events = Arc::new(Mutex::new(vec![]));
    let report = RefreshEngine::with_dependencies(
        RefreshRequest {
            reload: false,
            status_timeout: None,
            mode: RunMode::Refresh,
            target_tools: vec![ToolKind::Codex],
            protect_pane: None,
            wait_timeout: 1,
        },
        vec![Box::new(FakeHost {
            events: events.clone(),
            screen: "›".into(),
        })],
        Box::new(FakeUpdater {
            events: events.clone(),
            version: Mutex::new(1),
        }),
        Box::new(FakeProc {
            alive: Mutex::new(vec![]),
        }),
        clock(),
    )
    .unwrap();
    assert_eq!(report.summary.failed, 0);
    assert!(events.lock().unwrap().is_empty());
    assert!(matches!(
        report.instances[0].action,
        InstanceAction::Skipped(SkipReason::Unsupported)
    ))
}
#[test]
fn unsafe_states_never_update_or_send_terminal_input() {
    let _lock = isolate_lock();
    for screen in ["Approve this request?", "thinking", ""] {
        let events = Arc::new(Mutex::new(vec![]));
        let _ = RefreshEngine::with_dependencies(
            RefreshRequest {
                reload: false,
                status_timeout: None,
                mode: RunMode::Refresh,
                target_tools: vec![ToolKind::Codex],
                protect_pane: None,
                wait_timeout: 1,
            },
            vec![Box::new(FakeHost {
                events: events.clone(),
                screen: screen.into(),
            })],
            Box::new(FakeUpdater {
                events: events.clone(),
                version: Mutex::new(1),
            }),
            Box::new(FakeProc {
                alive: Mutex::new(vec![10]),
            }),
            clock(),
        )
        .unwrap();
        assert!(!events.lock().unwrap().contains(&"update".into()));
        assert!(events.lock().unwrap().iter().all(|x| x == "update"))
    }
}
#[derive(Default)]
struct World {
    reads: usize,
    events: Vec<String>,
    updated: bool,
    stage: u8,
    case: &'static str,
}
#[derive(Clone)]
struct Mock(Arc<Mutex<World>>);
impl Mock {
    fn rows(&self) -> Vec<ProcessInfo> {
        let w = self.0.lock().unwrap();
        let stage = w.stage;
        let shell =
            stage == 1 || stage == 2 && matches!(w.case, "recover" | "missing" | "rollback-fail");
        let mut parent = ProcessInfo {
            tool_hint: None,
            binding: Default::default(),
            pid: 9,
            ppid: 1,
            tty: "/dev/pts/1".into(),
            argv: vec!["bash".into()],
            cwd: Some("/work".into()),
            exe: Some("/bin/bash".into()),
            foreground: shell,
            active_children: vec![],
            exe_deleted: false,
            loaded_version: None,
        };
        if shell {
            if w.case == "wrong-shell" {
                parent.pid = 8
            }
            return vec![parent];
        }
        let pid = 10 + stage as u32;
        parent.active_children.push(pid);
        let mut ai = parent.clone();
        ai.pid = pid;
        ai.ppid = 9;
        ai.foreground = true;
        ai.active_children.clear();
        ai.exe = Some(
            if stage == 2 {
                "/new/codex"
            } else {
                "/old/codex"
            }
            .into(),
        );
        ai.loaded_version = Some(
            if stage == 2 && w.case != "version" {
                "2.0.0"
            } else {
                "1.0.0"
            }
            .into(),
        );
        if stage == 2 && w.case.starts_with("reload") {
            ai.exe = Some("/old/codex".into());
            ai.loaded_version = Some("1.0.0".into());
        }
        if w.case.starts_with("cask") {
            let prefix = if stage == 0 && w.case == "cask-other" {
                "/usr/local"
            } else {
                "/opt/homebrew"
            };
            let version = if stage == 2 {
                "1.10.0"
            } else if w.case == "cask-newer" {
                "1.11.0"
            } else {
                "1.9.0"
            };
            ai.exe = Some(format!("{prefix}/Caskroom/codex/{version}/codex"));
            ai.loaded_version = Some(version.into());
            if stage == 0 {
                match w.case {
                    "cask-mismatch" => ai.loaded_version = Some("1.8.0".into()),
                    "cask-deleted" => ai.exe_deleted = true,
                    "cask-other-file" => {
                        ai.exe = Some(format!("{prefix}/Caskroom/codex/{version}/other/codex"))
                    }
                    _ => (),
                }
            }
        }
        ai.argv = [
            "codex",
            "resume",
            if stage == 2 && w.case == "id" {
                "other"
            } else {
                "sess"
            },
        ]
        .map(String::from)
        .to_vec();
        if w.case.starts_with("mapped") {
            ai.binding = match (w.case, stage) {
                ("mapped-many", _) => PidBinding::Ambiguous,
                ("mapped-conflict", _) | ("mapped-wrong-new", 2) => {
                    PidBinding::Unique("other".into())
                }
                ("mapped-lost", 0) if w.updated => PidBinding::Missing,
                _ => PidBinding::Unique("sess".into()),
            };
            if stage == 0 && w.case != "mapped-conflict" {
                ai.argv = vec!["codex".into(), "--no-daemon".into()];
                if w.case == "mapped-unsafe" {
                    ai.argv.push("--settings".into())
                }
            }
        }
        if w.case.starts_with("claude") {
            let v = if stage == 2 {
                "2.1.351"
            } else if w.case == "claude-old" {
                "2.1.287"
            } else {
                "2.1.288"
            };
            ai.loaded_version = Some(v.into());
            ai.exe = Some(format!("/opt/homebrew/Caskroom/claude-code/{v}/claude"));
            ai.argv = vec!["claude".into(), "--resume".into(), "sess".into()];
            if w.case == "claude-pid" || w.case == "claude-no-id" {
                ai.argv.truncate(1);
                if w.case == "claude-pid" {
                    ai.binding = PidBinding::Unique("sess".into())
                }
            }
            if stage == 2 && w.case == "claude-wrong-id" {
                ai.argv[2] = "other".into()
            }
            if stage == 2 && w.case == "claude-wrong-version" {
                ai.loaded_version = None
            }
        }
        if w.updated && w.case == "child" {
            ai.active_children.push(30)
        }
        vec![parent, ai]
    }
}
impl ProcessInspector for Mock {
    fn inspect_tty(&self, tty: &str) -> io::Result<Vec<ProcessInfo>> {
        assert_eq!(tty, "/dev/pts/1");
        Ok(self.rows())
    }
    fn is_alive(&self, pid: u32) -> bool {
        self.rows().iter().any(|p| p.pid == pid)
    }
}
impl TerminalHost for Mock {
    fn bound(&self, id: &str, tty: &str) -> bool {
        let w = self.0.lock().unwrap();
        !(w.updated && w.case == "rebound") && id == "%3" && tty == "/dev/pts/1"
    }
    fn kind(&self) -> HostKind {
        HostKind::Tmux
    }
    fn list(&self) -> io::Result<Vec<DiscoveredInstance>> {
        let mut result = vec![];
        if let Some(p) = self.rows().get(1) {
            let w = self.0.lock().unwrap();
            result.push(DiscoveredInstance {
                location: Some("fixture:1.2".into()),
                binding: p.binding.clone(),
                host: self.kind(),
                target_id: "%3".into(),
                tool: if w.case.starts_with("claude") {
                    ToolKind::Claude
                } else {
                    ToolKind::Codex
                },
                pid: p.pid,
                tty: p.tty.clone(),
                argv: p.argv.clone(),
                cwd: p.cwd.clone(),
                exe_path: if w.case.starts_with("hint") {
                    None
                } else {
                    p.exe.clone()
                },
                loaded_version: p.loaded_version.clone(),
                has_children: !p.active_children.is_empty(),
                exe_deleted: p.exe_deleted,
                caller: w.case == "hint-caller"
                    || w.case == "reload-caller"
                    || w.updated && w.case == "caller",
                screen: String::new(),
            })
        }
        Ok(result)
    }
    fn capture(&self, _: &str) -> io::Result<String> {
        let mut w = self.0.lock().unwrap();
        w.reads += 1;
        if w.case == "reload-busy" {
            return Ok("working".into());
        }
        if w.case == "reload-late" && w.reads >= 3 {
            return Ok("› draft".into());
        }
        if w.case.starts_with("claude") {
            return Ok(match w.case {
                "claude-prose" => "/restart to apply\n❯",
                "claude-busy" => "Working\n──────\n❯\n──────\nUpdate installed · /restart to apply",
                "claude-draft" => "──────\n❯ draft\n──────\nUpdate installed · /restart to apply",
                "claude-gone" if w.updated => "❯",
                _ if w.stage == 2 => "❯",
                _ => "──────\n❯\n──────\nUpdate installed · /restart to apply",
            }
            .into());
        }
        Ok(
            if matches!(w.case,"wait"|"reload-wait") && w.reads <= 2 || w.case == "wait-timeout" {
                "working"
            } else if w.stage == 1 {
                "$"
            } else if w.case=="footer-draft" || w.updated && w.case=="footer-late-draft" {
                "› unfinished\nGPT-5.4 high\n← for agents · ? for shortcuts"
            } else if w.case=="footer-approval" || w.updated && w.case=="footer-late-approval" {
                "Allow this command?\n› Ask Codex to do anything\nGPT-5.4 high\n← for agents · ? for shortcuts"
            } else if w.case.starts_with("footer-"){
                "› Ask Codex to do anything\nGPT-5.4 high\n← for agents · ? for shortcuts"
            } else if w.updated && w.case == "busy" {
                "working"
            } else if w.stage == 2 && w.case == "fatal" {
                "session not found"
            } else {
                "›"
            }
            .into(),
        )
    }
    fn send_keys(&self, id: &str, k: &str) -> io::Result<()> {
        let mut w = self.0.lock().unwrap();
        if k == "/restart" {
            assert!(w.case.starts_with("claude"));
            w.events.push(k.into());
            if w.case == "claude-send-error" {
                return Err(io::Error::other("uncertain"));
            }
            if w.case != "claude-timeout" {
                w.stage = 2
            }
            return Ok(());
        }
        assert_eq!((id, k), ("%3", "/exit"));
        assert_eq!(w.stage, 0);
        w.events.push(k.into());
        if w.case != "timeout" {
            w.stage = 1
        }
        Ok(())
    }
    fn send_command(&self, id: &str, c: &str) -> io::Result<()> {
        assert_eq!(id, "%3");
        let mut w = self.0.lock().unwrap();
        assert!(matches!(w.stage, 1 | 2));
        w.events.push(c.into());
        w.stage += 1;
        if w.stage == 3 && w.case == "rollback-fail" {
            return Err(io::Error::other("failed"));
        }
        Ok(())
    }
}
impl UpdateExecutor for Mock {
    fn requires_caller(&self) -> bool {
        matches!(self.0.lock().unwrap().case, "detached" | "hint-caller")
    }
    fn stable(&self, _: ToolKind, _: &str) -> io::Result<String> {
        Ok("/bin/codex".into())
    }
    fn previous(&self, path: &str, v: &str) -> bool {
        path == "/old/codex" && v == "1.0.0"
    }
    fn installed(&self, _: ToolKind) -> io::Result<(String, String)> {
        let w = self.0.lock().unwrap();
        if w.case.starts_with("claude") {
            let v = if w.updated {
                "2.1.351"
            } else if w.case == "claude-old" {
                "2.1.287"
            } else {
                "2.1.288"
            };
            return Ok((
                v.into(),
                format!("/opt/homebrew/Caskroom/claude-code/{v}/claude"),
            ));
        }
        if w.case.starts_with("cask") {
            return Ok((
                "1.10.0".into(),
                "/opt/homebrew/Caskroom/codex/1.10.0/codex".into(),
            ));
        }
        Ok(if w.updated && w.case != "same" {
            ("2.0.0".into(), "/new/codex".into())
        } else {
            ("1.0.0".into(), "/old/codex".into())
        })
    }
    fn update(&self, _: ToolKind) -> io::Result<()> {
        let mut w = self.0.lock().unwrap();
        assert!(!w.updated);
        w.updated = true;
        w.events.push("update".into());
        if w.case == "error" {
            return Err(io::Error::other("failed"));
        }
        Ok(())
    }
    fn executable(&self, _: &str) -> bool {
        self.0.lock().unwrap().case != "missing"
    }
}
fn run_case(case: &'static str) -> (InstanceOutcome, Vec<String>) {
    let _lock = isolate_lock();
    let m = Mock(Arc::new(Mutex::new(World {
        case,
        ..Default::default()
    })));
    let mut r = RefreshEngine::with_dependencies(
        RefreshRequest {
            reload: false,
            status_timeout: None,
            mode: if case.starts_with("wait") {
                RunMode::RefreshWait
            } else {
                RunMode::Refresh
            },
            target_tools: if case.starts_with("claude") {
                vec![ToolKind::Claude]
            } else {
                vec![ToolKind::Codex, ToolKind::Codex]
            },
            protect_pane: None,
            wait_timeout: 1,
        },
        vec![Box::new(m.clone())],
        Box::new(m.clone()),
        Box::new(m.clone()),
        clock(),
    )
    .unwrap();
    let events = m.0.lock().unwrap().events.clone();
    (r.instances.remove(0), events)
}
#[test]
fn in_place_restart_and_four_point_verification() {
    let (o, e) = run_case("ok");
    assert_eq!(o.action, InstanceAction::RestartedVerified);
    assert_eq!(o.new_pid, Some(12));
    assert_eq!(
        e,
        [
            "update",
            "/exit",
            "cd -- '/work' && '/bin/codex' resume 'sess'"
        ]
    );
}
#[test]
fn transaction_refusal_matrix() {
    for (case, action, n) in [
        ("rebound", Skipped(Unsupported), 1),
        ("wait-timeout", Skipped(WaitTimeout), 0),
        ("same", Skipped(UpToDate), 1),
        ("error", Skipped(ToolUpdateFailed), 1),
        ("busy", Skipped(NotIdle(SessionState::Busy)), 1),
        ("child", Skipped(NotIdle(SessionState::Busy)), 1),
        ("caller", Skipped(Caller), 1),
        ("timeout", FailedExitTimeout, 2),
        ("wrong-shell", FailedExitTimeout, 2),
        ("version", FailedVerification, 3),
        ("id", FailedVerification, 3),
        ("fatal", FailedVerification, 3),
        ("missing", FailedVerification, 3),
        ("rollback-fail", FailedVerification, 4),
        ("recover", RecoveredToPreviousVersion, 4),
    ] {
        let (out, e) = run_case(case);
        assert_eq!(out.action, action, "{case}");
        assert_eq!(e.len(), n, "{case}");
        if n >= 2 {
            assert!(out.manual_recovery_command.unwrap().contains("'sess'"))
        }
        if n == 4 {
            assert!(e[3].contains("'/old/codex'"))
        }
        if case == "recover" {
            assert_eq!(out.new_pid, Some(13));
            assert_eq!(out.version_after.as_deref(), Some("1.0.0"))
        }
    }
}
#[test]
fn update_commands() {
    use update::plan;
    let (brew, args) = plan(
        ToolKind::Claude,
        "/bin/claude",
        "/opt/homebrew/Caskroom/claude-code@latest/1.0.0/claude",
    )
    .unwrap();
    assert_eq!(brew, "/opt/homebrew/bin/brew");
    assert_eq!(args, ["upgrade", "--cask", "claude-code@latest"]);
    assert!(plan(
        ToolKind::Codex,
        "/bin/codex",
        "/usr/local/Caskroom/unknown/1/cli"
    )
    .is_err());
    assert_eq!(
        plan(ToolKind::Agy, "/bin/agy", "/bin/agy").unwrap().1,
        ["update"]
    );
}
#[test]
fn wait_until_idle() {
    let (o, e) = run_case("wait");
    assert_eq!(o.action, RestartedVerified);
    assert_eq!(e.len(), 3);
}
struct Pair(Mock, Mock);
impl ProcessInspector for Pair {
    fn inspect_tty(&self, tty: &str) -> io::Result<Vec<ProcessInfo>> {
        if tty == "/dev/pts/1" {
            return Ok(self.0.rows());
        }
        let mut rows = self.1.rows();
        for p in &mut rows {
            p.tty = tty.into();
            p.pid += 100;
            p.ppid += 100;
            for c in &mut p.active_children {
                *c += 100
            }
        }
        Ok(rows)
    }
    fn is_alive(&self, p: u32) -> bool {
        if p >= 100 {
            self.1.is_alive(p - 100)
        } else {
            self.0.is_alive(p)
        }
    }
}
impl TerminalHost for Pair {
    fn kind(&self) -> HostKind {
        HostKind::Tmux
    }
    fn bound(&self, id: &str, tty: &str) -> bool {
        matches!((id, tty), ("%3", "/dev/pts/1") | ("%4", "/dev/pts/2"))
    }
    fn list(&self) -> io::Result<Vec<DiscoveredInstance>> {
        let mut rows = self.0.list()?;
        for mut p in self.1.list()? {
            p.pid += 100;
            p.target_id = "%4".into();
            p.tty = "/dev/pts/2".into();
            rows.push(p)
        }
        Ok(rows)
    }
    fn capture(&self, id: &str) -> io::Result<String> {
        if id == "%3" {
            self.0.capture(id)
        } else {
            self.1.capture(id)
        }
    }
    fn send_keys(&self, id: &str, c: &str) -> io::Result<()> {
        if id == "%3" {
            self.0.send_keys(id, c)
        } else {
            self.1.send_keys("%3", c)
        }
    }
    fn send_command(&self, id: &str, c: &str) -> io::Result<()> {
        if id == "%3" {
            self.0.send_command(id, c)
        } else {
            self.1.send_command("%3", c)
        }
    }
}
#[test]
fn two_panes_share_one_update() {
    let _lock = isolate_lock();
    let a = Mock(Default::default());
    let b = Mock(Default::default());
    let r = RefreshEngine::with_dependencies(
        RefreshRequest {
            reload: false,
            status_timeout: None,
            mode: RunMode::Refresh,
            target_tools: vec![ToolKind::Codex],
            protect_pane: None,
            wait_timeout: 1,
        },
        vec![Box::new(Pair(a.clone(), b.clone()))],
        Box::new(a.clone()),
        Box::new(Pair(a.clone(), b.clone())),
        clock(),
    )
    .unwrap();
    assert_eq!(r.summary.restarted, 2);
    assert_eq!(a.0.lock().unwrap().events.len(), 3);
    assert_eq!(b.0.lock().unwrap().events.len(), 2);
}
#[test]
fn offline_cli_transactions() {
    let _lock = isolate_lock();
    for (case, flag, code, writes) in [
        ("ok", "", 0, 3),
        ("wrong-shell", "", 12, 2),
        ("recover", "", 12, 4),
        ("error", "", 11, 1),
        ("busy", "", 10, 1),
        ("ok", "--status", 0, 0),
        ("ok", "--dry-run", 0, 0),
        ("wait", "--wait", 0, 3),
    ] {
        let m = Mock(Arc::new(Mutex::new(World {
            case,
            ..Default::default()
        })));
        let mut out = vec![];
        let mut err = vec![];
        let args = ["ai-refresh", "codex", "--format", "json", flag]
            .into_iter()
            .filter(|s| !s.is_empty())
            .map(Into::into);
        let result = crate::cli::run_with_args(
            args,
            |request| {
                RefreshEngine::with_dependencies(
                    request,
                    vec![Box::new(m.clone())],
                    Box::new(m.clone()),
                    Box::new(m.clone()),
                    clock(),
                )
            },
            &mut out,
            &mut err,
        );
        assert_eq!(result, code, "{case} {flag}");
        let report: RefreshReport = serde_json::from_slice(&out).unwrap();
        assert_eq!(report.instances.len(), 1);
        assert_eq!(m.0.lock().unwrap().events.len(), writes);
        if case == "recover" {
            assert_eq!(report.summary.recovered, 1);
            assert!(report.instances[0].diagnostic.is_some())
        }
    }
}

#[test]
fn cask_catchup() {
    for case in [
        "cask-other",
        "cask-newer",
        "cask-mismatch",
        "cask-other-file",
    ] {
        let (o, e) = run_case(case);
        assert_eq!(o.action, Skipped(Unsupported));
        assert!(e.is_empty());
    }
    for case in ["cask", "cask-deleted"] {
        let (o, e) = run_case(case);
        assert_eq!(o.action, RestartedVerified);
        assert_eq!(e, ["/exit", "cd -- '/work' && '/bin/codex' resume 'sess'"]);
    }
}

#[test]
fn isolated_update_executor() {
    use std::{
        fs,
        os::unix::fs::{symlink, PermissionsExt},
    };
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    let exe = root.join("fixture");
    let path = root.join("codex");
    symlink(&exe, &path).unwrap();
    let u = SystemUpdateExecutor {
        path: root.clone().into(),
    };
    let t = ToolKind::Codex;
    assert!(u.installed(t).is_err());
    fs::write(
        &exe,
        r#"#!/bin/sh
case "$1" in
 --version) echo 'fixture 1.2.3';;
 update) echo updated > "$0.log";;
 *) exit 1;;
esac
"#,
    )
    .unwrap();
    fs::set_permissions(&exe, fs::Permissions::from_mode(0o700)).unwrap();
    let image = u.installed(t).unwrap();
    assert_eq!(image.1, exe.to_str().unwrap());
    assert!(u.previous(&image.1, "1.2.3"));
    assert_eq!(u.stable(t, &image.1).unwrap(), path.to_str().unwrap());
    u.update(t).unwrap();
    assert!(root.join("codex.log").exists());
    fs::write(&exe, "#!/bin/sh\necho '1.2.3 2.3.4'").unwrap();
    assert!(u.installed(t).is_err());
    fs::write(&exe, "#!/bin/sh\nexit 1").unwrap();
    assert!(u.update(t).is_err());
    assert!(u.installed(t).is_err());
    for p in [
        "/x/Cellar/codex",
        "/opt/homebrew/Caskroom/other/1/x",
        "/unknown/Caskroom/codex/1/x",
    ] {
        assert!(update::plan(t, "/bin/codex", p).is_err());
    }
    assert_eq!(
        update::plan(ToolKind::Agy, "/bin/agy", "/opt/homebrew/Caskroom/agy/1/x")
            .unwrap()
            .1,
        ["update"]
    );
}
#[test]
fn text_and_errors() {
    let (instance, _) = run_case("wrong-shell");
    let mut out = vec![];
    let code = crate::cli::run_with_args(
        ["ai-refresh".into()],
        |req| {
            let mut report = RefreshReport {
                schema_version: 1,
                mode: req.mode,
                target_tools: req.target_tools,
                tools: vec![ToolVersionSummary {
                    tool: ToolKind::Codex,
                    before: None,
                    after: None,
                    binary_path: None,
                    update_succeeded: None,
                    error: None,
                }],
                instances: vec![instance],
                summary: Default::default(),
                warnings: vec!["fixture".into()],
            };
            report.recompute_counts();
            Ok(report)
        },
        &mut out,
        &mut vec![],
    );
    assert_eq!(code, 12);
    assert!(String::from_utf8(out).unwrap().contains("手動復原"));
    for (arg, err, code) in [
        ("unknown", EngineError::HostFatal("".into()), 2),
        ("agy", EngineError::HostFatal("fixture".into()), 1),
        ("claude", EngineError::LockBusy("fixture".into()), 15),
    ] {
        assert_eq!(
            crate::cli::run_with_args(
                ["ai-refresh".into(), arg.into()],
                |_| Err(err),
                &mut vec![],
                &mut vec![]
            ),
            code
        );
    }
}
#[test]
fn lock_before_discovery() {
    let _guard = isolate_lock();
    let path = PathBuf::from(std::env::var_os("AI_REFRESH_LOCK").unwrap());
    let _held = FileLock::try_acquire(&path).unwrap();
    let req = || RefreshRequest {
        reload: false,
        status_timeout: None,
        mode: RunMode::Refresh,
        target_tools: vec![],
        protect_pane: None,
        wait_timeout: 1,
    };
    assert!(matches!(
        RefreshEngine::execute(req()),
        Err(EngineError::LockBusy(_))
    ));
    assert!(matches!(
        RefreshEngine::with_hosts(req(), vec![]),
        Err(EngineError::LockBusy(_))
    ));
    let now = SystemClock.now();
    SystemClock.sleep(Duration::ZERO);
    assert!(SystemClock.now() >= now);
}

#[test]
fn footer_rechecked_before_exit() {
    use SessionState::*;
    for (case, state, updated) in [
        ("footer-draft", Unknown, false),
        ("footer-approval", AwaitingApproval, false),
        ("footer-late-draft", Unknown, true),
        ("footer-late-approval", AwaitingApproval, true),
    ] {
        let (out, events) = run_case(case);
        assert_eq!(out.action, Skipped(NotIdle(state)));
        if updated {
            assert_eq!(events, ["update"])
        } else {
            assert!(events.is_empty())
        }
    }
    let (out, events) = run_case("footer-idle");
    assert_eq!(out.action, RestartedVerified);
    assert_eq!(
        events,
        [
            "update",
            "/exit",
            "cd -- '/work' && '/bin/codex' resume 'sess'"
        ]
    );
}

#[test]
fn detached_caller_requires_valid_protection() {
    let _guard = isolate_lock();
    for (args, code) in [
        (vec!["--protect-pane", "%3"], 0),
        (vec!["--protect-pane", "%99"], 1),
        (vec!["--protect-pane", "bad"], 2),
        (vec!["--protect-pane", "%"], 2),
        (vec![], 1),
        (vec!["--dry-run"], 0),
        (vec!["--wait"], 1),
        (vec!["--reload"], 1),
        (vec!["--reload", "--protect-pane", "%3"], 0),
    ] {
        let mock = Mock(Arc::new(Mutex::new(World {
            case: "detached",
            ..Default::default()
        })));
        let mut out = vec![];
        let mut err = vec![];
        let cli = ["ai-refresh", "codex"]
            .into_iter()
            .chain(args.clone())
            .map(Into::into);
        let result = crate::cli::run_with_args(
            cli,
            |r| {
                RefreshEngine::with_dependencies(
                    r,
                    vec![Box::new(mock.clone())],
                    Box::new(mock.clone()),
                    Box::new(mock.clone()),
                    clock(),
                )
            },
            &mut out,
            &mut err,
        );
        assert_eq!(result, code);
        assert!(mock.0.lock().unwrap().events.is_empty());
        if code == 0 {
            assert!(String::from_utf8(out)
                .unwrap()
                .contains(if args.contains(&"%3") {
                    "保護呼叫者"
                } else {
                    "無法辨識呼叫者"
                }));
        }
    }
}

#[test]
fn pid_resolution_rechecked_and_never_overrides_conflicts() {
    for case in ["mapped-many", "mapped-conflict", "mapped-unsafe"] {
        let (out, events) = run_case(case);
        assert_eq!(out.action, Skipped(MissingConversationId), "{case}");
        assert!(events.is_empty());
    }
    let (out, events) = run_case("mapped-lost");
    assert_eq!(out.action, Skipped(Exited));
    assert_eq!(events, ["update"]);
    let (out, _) = run_case("mapped-wrong-new");
    assert_eq!(out.action, FailedVerification);
    let (out, events) = run_case("mapped");
    assert_eq!(out.action, RestartedVerified);
    assert_eq!(
        events[2],
        "cd -- '/work' && '/bin/codex' resume '--no-daemon' 'sess'"
    );
}

#[test]
fn claude_native_is_single_shot() {
    for case in [
        "claude-offer",
        "claude-pid",
        "claude-timeout",
        "claude-send-error",
        "claude-wrong-id",
        "claude-wrong-version",
    ] {
        let (o, e) = run_case(case);
        assert_eq!(e, ["update", "/restart"], "{case}");
        assert_eq!(
            o.action,
            if matches!(case, "claude-offer" | "claude-pid") {
                RestartedVerified
            } else {
                FailedVerification
            },
            "{case}"
        );
        if o.action == FailedVerification {
            let cmd = o.manual_recovery_command.as_deref().unwrap();
            assert!(cmd.starts_with("cd -- '/work' && ") && cmd.ends_with("--resume 'sess'"));
        } else {
            assert!(o.manual_recovery_command.is_none());
        }
    }
    for case in ["claude-prose", "claude-old", "claude-gone"] {
        let (o, e) = run_case(case);
        assert_eq!(o.action, RestartedVerified);
        assert_eq!(e[1], "/exit");
        assert!(e[2].ends_with("--resume 'sess'"));
    }
    for case in ["claude-no-id", "claude-busy", "claude-draft"] {
        let (o, e) = run_case(case);
        assert!(matches!(o.action, Skipped(_)));
        assert!(e.is_empty());
    }
}
#[test]
fn native_install_requires_same_directory_and_version() {
    let image = |prefix: &str, v: &str| {
        (
            v.to_string(),
            format!("/{prefix}/.local/share/claude/versions/{v}"),
        )
    };
    let old = image("a", "2.1.288");
    let new = image("a", "2.1.351");
    assert!(same_source(ToolKind::Claude, &old, &new));
    assert!(!same_source(ToolKind::Claude, &old, &image("b", "2.1.351")));
    assert!(!same_source(ToolKind::Codex, &old, &new));
    let host = FakeHost {
        events: Default::default(),
        screen: String::new(),
    };
    let mut d = host.list().unwrap().remove(0);
    d.tool = ToolKind::Claude;
    assert!(!native_claude(&d, &new));
    d.loaded_version = Some(old.0.clone());
    d.exe_path = None;
    assert!(!native_claude(&d, &new));
    d.exe_path = Some("/usr/bin/claude".into());
    assert!(!native_claude(&d, &new));
    d.binding = PidBinding::Unique("fixture".into());
    d.argv = vec!["claude".into()];
    assert_eq!(
        resume_args(&d).unwrap().1,
        ["claude", "--resume", "fixture"]
    );
    d.tool = ToolKind::Agy;
    d.argv = vec!["agy".into()];
    assert_eq!(
        resume_args(&d).unwrap().1,
        ["agy", "--conversation", "fixture"]
    );
    d.argv.clear();
    assert!(resume_args(&d).is_none());
}

#[test]
fn reload_never_upgrades() {
    let _lock = isolate_lock();
    for (case, dry, expected) in [
        ("reload", false, RestartedVerified),
        ("reload-wait", false, RestartedVerified),
        ("reload", true, WouldRestart),
        (
            "footer-draft",
            false,
            Skipped(NotIdle(SessionState::Unknown)),
        ),
        (
            "footer-approval",
            false,
            Skipped(NotIdle(SessionState::AwaitingApproval)),
        ),
        ("reload-busy", false, Skipped(NotIdle(SessionState::Busy))),
        ("reload-caller", false, Skipped(Caller)),
        ("mapped-unsafe", false, Skipped(MissingConversationId)),
        (
            "reload-late",
            false,
            Skipped(NotIdle(SessionState::Unknown)),
        ),
    ] {
        let m = Mock(Arc::new(Mutex::new(World {
            case,
            ..Default::default()
        })));
        let mut out = vec![];
        let mut err = vec![];
        let mut args = vec!["ai-refresh", "codex", "--reload", "--format", "json"];
        if case == "reload-wait" {
            args.push("--wait")
        }
        if dry {
            args.push("--dry-run")
        }
        let code = crate::cli::run_with_args(
            args.into_iter().map(Into::into),
            |r| {
                RefreshEngine::with_dependencies(
                    r,
                    vec![Box::new(m.clone())],
                    Box::new(m.clone()),
                    Box::new(m.clone()),
                    clock(),
                )
            },
            &mut out,
            &mut err,
        );
        assert_ne!(code, 2);
        let report: RefreshReport = serde_json::from_slice(&out).unwrap();
        assert_eq!(report.instances[0].action, expected, "{case}");
        assert_eq!(report.tools[0].update_succeeded, None);
        let w = m.0.lock().unwrap();
        assert!(!w.updated);
        if expected == RestartedVerified {
            assert_eq!(
                w.events,
                ["/exit", "cd -- '/work' && '/bin/codex' resume 'sess'"]
            );
        } else {
            assert!(w.events.is_empty());
        }
    }
}

#[test]
fn timed_status_retains_completed_rows_and_bounds_concurrency() {
    use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
    #[derive(Default)]
    struct Slow {
        active: AtomicUsize,
        peak: AtomicUsize,
    }
    impl TerminalHost for Slow {
        fn kind(&self) -> HostKind {
            HostKind::Tmux
        }
        fn list(&self) -> io::Result<Vec<DiscoveredInstance>> {
            let d = FakeHost {
                events: Default::default(),
                screen: String::new(),
            }
            .list()?
            .remove(0);
            Ok((1..=21)
                .map(|pid| DiscoveredInstance {
                    pid,
                    tool: if pid == 21 {
                        ToolKind::Agy
                    } else {
                        ToolKind::Codex
                    },
                    target_id: format!("%{pid}"),
                    tty: format!("/dev/mock{pid}"),
                    ..d.clone()
                })
                .collect())
        }
        fn capture(&self, id: &str) -> io::Result<String> {
            self.peak
                .fetch_max(self.active.fetch_add(1, SeqCst) + 1, SeqCst);
            thread::sleep(Duration::from_millis(if id == "%1" { 1800 } else { 20 }));
            self.active.fetch_sub(1, SeqCst);
            assert!(self.peak.load(SeqCst) <= 6);
            if id == "%2" {
                return Err(io::Error::other("fixture"));
            }
            Ok("›".into())
        }
        fn send_keys(&self, _: &str, _: &str) -> io::Result<()> {
            panic!()
        }
        fn send_command(&self, _: &str, _: &str) -> io::Result<()> {
            panic!()
        }
    }
    let start = Instant::now();
    let mut out = vec![];
    let events = Arc::new(Mutex::new(vec![]));
    let code = crate::cli::run_with_args(
        [
            "ai-refresh",
            "--status",
            "--timeout",
            "1",
            "--format",
            "json",
        ]
        .map(Into::into),
        |r| {
            RefreshEngine::with_dependencies(
                r,
                vec![Box::new(Slow::default())],
                Box::new(FakeUpdater {
                    events: events.clone(),
                    version: Mutex::new(1),
                }),
                Box::new(FakeProc {
                    alive: Default::default(),
                }),
                clock(),
            )
        },
        &mut out,
        &mut vec![],
    );
    assert_eq!(code, 0);
    let r: RefreshReport = serde_json::from_slice(&out).unwrap();
    assert_eq!(r.summary.total, 21);
    assert!(r.instances.iter().any(|i| i.pid == 21
        && i.state == SessionState::Unknown
        && i.action == Skipped(Unsupported)));
    assert_eq!(r.summary.skipped, 3);
    assert!(r.warnings.iter().any(|w| w.contains("逾時")));
    assert_eq!(
        r.instances
            .iter()
            .filter(|i| i.state == SessionState::Idle)
            .count(),
        18
    );
    assert!(events.lock().unwrap().is_empty());
    assert!(start.elapsed() < Duration::from_millis(1600));
}

#[test]
fn bounded_read_command() {
    use crate::tools::{read_output, set_deadline};
    use std::process::Command;
    thread::spawn(|| {
        set_deadline(Instant::now() + Duration::from_millis(300));
        assert_eq!(
            read_output(Command::new("/bin/echo").arg("fixture"))
                .unwrap()
                .stdout,
            b"fixture\n"
        );
        for _ in 0..2 {
            assert_eq!(
                read_output(Command::new("/bin/sleep").arg("2"))
                    .unwrap_err()
                    .kind(),
                io::ErrorKind::TimedOut
            );
        }
    })
    .join()
    .unwrap();
}

#[test]
fn hint_only_is_never_a_write_target_or_caller_authority() {
    let _lock = isolate_lock();
    for flags in [
        "--status",
        "--dry-run --reload",
        "--reload",
        "--wait",
        "",
        "--status --format json",
        "--reload --protect-pane %3",
    ] {
        let protected = flags.contains("protect");
        let m = Mock(Arc::new(Mutex::new(World {
            case: if protected { "hint-caller" } else { "hint" },
            ..Default::default()
        })));
        let mut out = vec![];
        let code = crate::cli::run_with_args(
            ["ai-refresh", "codex"]
                .into_iter()
                .chain(flags.split_whitespace())
                .map(Into::into),
            |r| {
                RefreshEngine::with_dependencies(
                    r,
                    vec![Box::new(m.clone())],
                    Box::new(m.clone()),
                    Box::new(m.clone()),
                    clock(),
                )
            },
            &mut out,
            &mut vec![],
        );
        let w = m.0.lock().unwrap();
        assert!(w.events.is_empty() && !w.updated && w.reads == 0, "{flags}");
        if protected {
            assert_eq!(code, 1);
            continue;
        }
        if flags.contains("json") {
            let report: RefreshReport = serde_json::from_slice(&out).unwrap();
            let row = &report.instances[0];
            assert_eq!(row.action, Skipped(Unsupported));
            assert_eq!(row.state, SessionState::Unknown);
            assert!(row.diagnostic.as_ref().unwrap().contains("不可重啟"));
        } else {
            assert!(String::from_utf8(out).unwrap().contains("不可重啟"))
        }
    }
}
