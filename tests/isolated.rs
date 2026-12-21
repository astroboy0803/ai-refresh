#![cfg(target_os = "macos")]
use ai_refresh::{engine::*, host::*, model::*};
use std::{
    fs, io,
    os::unix::fs::symlink,
    path::{Path, PathBuf},
    process::{Command, Output},
    sync::Arc,
    thread::sleep,
    time::Duration,
};
struct Lab {
    root: PathBuf,
    session: Option<String>,
}
fn script(code: &str, args: &[&str]) -> Output {
    Command::new("/usr/bin/osascript")
        .args(["-e", code])
        .args(args)
        .output()
        .unwrap()
}
impl Lab {
    fn tmux(&self) -> Command {
        let mut cmd = Command::new("tmux");
        cmd.env_remove("TMUX")
            .env_remove("TMUX_PANE")
            .arg("-S")
            .arg(self.root.join("test.sock"))
            .args(["-f", "/dev/null"]);
        cmd
    }
    fn start(&mut self, iterm: bool) {
        let cmd=format!("/usr/bin/env -i HOME={} TERM=xterm-256color PATH=/bin:/usr/bin LANG=en_US.UTF-8 /bin/bash -i", self.root.display());
        if iterm {
            let o = script(
                r#"on run argv
set shellCmd to item 1 of argv
tell application id "com.googlecode.iterm2"
 set w to (create window with default profile command shellCmd)
 return (get unique ID of current session of current tab of w)
end tell
end run"#,
                &[&cmd],
            );
            assert!(o.status.success(), "new test window");
            let id = String::from_utf8(o.stdout).unwrap().trim().to_owned();
            assert!(!id.is_empty());
            self.session = Some(id)
        } else {
            assert!(self
                .tmux()
                .args(["new-session", "-d", "-x", "110", "-y", "32"])
                .arg(format!("exec {cmd}"))
                .output()
                .unwrap()
                .status
                .success());
        }
    }
}
impl Drop for Lab {
    fn drop(&mut self) {
        if let Some(id) = &self.session {
            let o = script(
                r#"on run argv
set wanted to item 1 of argv
tell application id "com.googlecode.iterm2"
 repeat with w in windows
 repeat with t in tabs of w
 repeat with s in sessions of t
 if (get unique ID of s) is wanted then
 tell s to close
 return
 end if
 end repeat
 end repeat
 end repeat
end tell
end run"#,
                &[id],
            );
            if !o.status.success() {
                eprintln!("session cleanup failed")
            }
        } else if self.root.join("test.sock").exists() {
            let _ = self.tmux().arg("kill-server").output();
        }
    }
}
struct Scope(Arc<Lab>);
impl CommandRunner for Scope {
    fn run(&self, p: &str, args: &[String]) -> io::Result<Output> {
        if p == "ps" {
            return SystemRunner.run(p, args);
        }
        if let Some(id) = &self.0.session {
            assert_eq!(p, "/usr/bin/osascript");
            let target = args.last().unwrap();
            assert!((args.len() == 3 && target.is_empty()) || target == id);
            let mut o = SystemRunner.run(p, args)?;
            assert!(o.status.success(), "AppleScript failure");
            if target.is_empty() {
                o.stdout = String::from_utf8_lossy(&o.stdout)
                    .lines()
                    .filter(|row| row.split('\t').next() == Some(id))
                    .collect::<Vec<_>>()
                    .join("\n")
                    .into_bytes();
                assert!(!o.stdout.is_empty(), "test session missing")
            }
            Ok(o)
        } else {
            assert_eq!(p, "tmux");
            self.0.tmux().args(args).output()
        }
    }
}
struct Fake(PathBuf);
impl UpdateExecutor for Fake {
    fn requires_caller(&self) -> bool {
        false
    }
    fn installed(&self, t: ToolKind) -> io::Result<(String, String)> {
        let real = self.0.join(t.name()).canonicalize()?;
        assert!(real.starts_with(&self.0));
        let o = Command::new(&real)
            .arg("--version")
            .current_dir(&self.0)
            .output()?;
        Ok((
            String::from_utf8(o.stdout).unwrap().trim().into(),
            real.display().to_string(),
        ))
    }
    fn stable(&self, t: ToolKind, _: &str) -> io::Result<String> {
        Ok(self.0.join(t.name()).display().to_string())
    }
    fn update(&self, t: ToolKind) -> io::Result<()> {
        let next = if self.0.join(".local").exists() {
            self.0.join(".local/share/claude/versions/2.1.351")
        } else {
            self.0.join("new").join(t.name())
        };
        symlink(next, self.0.join("link"))?;
        fs::rename(self.0.join("link"), self.0.join(t.name()))
    }
    fn executable(&self, p: &str) -> bool {
        Path::new(p).starts_with(self.0.join("old"))
    }
    fn previous(&self, p: &str, v: &str) -> bool {
        self.executable(p) && v == "1.0.0"
    }
}
fn scenario(binary: &Path, tool: ToolKind, case: &str, iterm: bool) {
    let tmp = tempfile::tempdir_in("/private/tmp").unwrap();
    let root = tmp.path();
    let name = tool.name();
    let native = case.starts_with("native");
    let _home = if native {
        Some(PrivateHome::set(root))
    } else {
        None
    };
    if native {
        let dir = root.join(".local/share/claude/versions");
        fs::create_dir_all(&dir).unwrap();
        for v in ["2.1.288", "2.1.351"] {
            fs::copy(binary, dir.join(v)).unwrap();
        }
        symlink(dir.join("2.1.288"), root.join(name)).unwrap();
    } else {
        for dir in ["old", "new"] {
            fs::create_dir(root.join(dir)).unwrap();
            fs::copy(binary, root.join(dir).join(name)).unwrap();
        }
        symlink(root.join("old").join(name), root.join(name)).unwrap();
    }
    fs::write(root.join("scenario"), case).unwrap();
    if case == "caller" {
        symlink(std::env::current_exe().unwrap(), root.join("probe")).unwrap();
        symlink(
            Command::new("which")
                .arg("tmux")
                .output()
                .map(|o| String::from_utf8(o.stdout).unwrap().trim().to_string())
                .unwrap(),
            root.join("tmux"),
        )
        .unwrap();
    }
    let args = match tool {
        ToolKind::Codex => "resume fixture",
        ToolKind::Claude if native => "",
        ToolKind::Claude => "--resume=fixture",
        ToolKind::Agy => "--conversation=fixture",
    };
    fs::write(
        root.join(".bashrc"),
        format!("cd -- \"$HOME\" || exit\nset -m\nPS1='$ '\n\"$HOME/{name}\" {args}\n"),
    )
    .unwrap();
    let mut lab = Lab {
        root: root.into(),
        session: None,
    };
    lab.start(iterm);
    let lab = Arc::new(lab);
    let runner = Box::new(Scope(lab.clone()));
    let host: Box<dyn TerminalHost> = if iterm {
        Box::new(Iterm2Host { runner })
    } else {
        Box::new(TmuxHost { runner })
    };
    for _ in 0..100 {
        if root.join("started").exists() {
            break;
        }
        sleep(Duration::from_millis(100))
    }
    assert!(root.join("started").exists(), "test startup");
    let list = host.list().unwrap();
    let d = &list[0];
    assert_eq!(d.cwd.as_deref(), root.to_str());
    assert!(
        d.exe_path
            .as_ref()
            .is_some_and(|p| Path::new(p) == root.join(name).canonicalize().unwrap()),
        "image"
    );
    assert!(host.bound(&d.target_id, &d.tty), "binding");
    let rows = ProcInspector::system().inspect_tty(&d.tty).unwrap();
    assert_eq!(rows.iter().filter(|p| p.foreground).count(), 1);
    assert_eq!(
        fs::read_to_string(root.join("started")).unwrap(),
        if native { "2.1.288" } else { "1.0.0" }
    );
    if case == "caller" {
        assert!(root.join("direct").exists());
        let output = Command::new(root.join("probe"))
            .current_dir(root)
            .env_clear()
            .env("PATH", "/usr/bin:/bin")
            .env("LANG", "en_US.UTF-8")
            .env("TERM", "xterm-256color")
            .env("HOME", root)
            .env("LAB_PROBE", "detached")
            .args(["--ignored", "--exact", "isolated_terminals"])
            .output()
            .unwrap();
        if !output.status.success() {
            for line in String::from_utf8_lossy(&output.stdout).lines() {
                if let Some((_, loc)) = line.split_once("tests/isolated.rs:") {
                    eprintln!(
                        "nested failure at {}",
                        loc.chars()
                            .take_while(|c| c.is_ascii_digit())
                            .collect::<String>()
                    );
                }
            }
        }
        assert!(output.status.success() && root.join("detached").exists());
        assert!(!root.join("exited").exists());
        eprintln!("tmux direct caller excluded, detached refused, explicit protection excluded");
        return;
    }
    if case == "wait" {
        assert_eq!(
            ai_refresh::tool::classify_state(tool, &host.capture(&d.target_id).unwrap(), false),
            SessionState::Busy
        );
        let path = root.join("ready");
        std::thread::spawn(move || {
            sleep(Duration::from_secs(4));
            fs::write(path, "").unwrap();
        });
    }
    std::env::set_var("AI_REFRESH_LOCK", root.join("lock"));
    let report = RefreshEngine::with_dependencies(
        RefreshRequest {
            reload: false,
            status_timeout: None,
            mode: if case == "wait" {
                RunMode::RefreshWait
            } else {
                RunMode::Refresh
            },
            target_tools: vec![tool],
            protect_pane: None,
            wait_timeout: 15,
        },
        vec![host],
        Box::new(Fake(root.into())),
        Box::new(ProcInspector::system()),
        Box::new(SystemClock),
    )
    .unwrap();
    assert_eq!(
        report.instances.len(),
        1,
        "inventory warnings {}",
        report.warnings.len()
    );
    let out = &report.instances[0];
    if matches!(out.action, InstanceAction::Skipped(SkipReason::Unsupported)) {
        eprintln!(
            "updated={:?} diagnostic={:?}",
            report.tools[0].update_succeeded, out.diagnostic
        );
    }
    eprintln!(
        "{:?} {:?} {case} {:?} {:?}",
        out.host, tool, out.state, out.action
    );
    use InstanceAction::*;
    match case {
        "draft" | "approval" => {
            assert_eq!(
                out.action,
                Skipped(SkipReason::NotIdle(if case == "draft" {
                    SessionState::Unknown
                } else {
                    SessionState::AwaitingApproval
                }))
            );
            assert!(!root.join("exited").exists());
            assert!(root
                .join(name)
                .canonicalize()
                .unwrap()
                .starts_with(root.join("old")))
        }
        "native" | "native-conflict" => {
            assert_eq!(
                fs::read_to_string(root.join("events")).unwrap(),
                "/restart\n"
            );
            assert_eq!(out.id_source.as_deref(), Some("pid"));
            assert_eq!(
                out.action,
                if case == "native" {
                    RestartedVerified
                } else {
                    FailedVerification
                }
            );
        }
        "rollback" => assert_eq!(out.action, RecoveredToPreviousVersion),
        _ => {
            assert_eq!(out.action, RestartedVerified);
            assert_ne!(out.new_pid, Some(out.pid));
            assert_eq!(fs::read_to_string(root.join("started")).unwrap(), "2.0.0");
        }
    }
}
#[test]
#[ignore = "explicit isolated terminal test"]
fn isolated_terminals() {
    if let Ok(mode) = std::env::var("LAB_PROBE") {
        caller_probe(&mode);
        return;
    }
    run_lab(false)
}
#[test]
#[ignore = "explicit new iTerm2 session"]
fn isolated_iterm() {
    run_lab(true)
}
fn run_lab(iterm: bool) {
    static SERIAL: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _guard = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    for name in ["TMUX", "TMUX_PANE", "ITERM_SESSION_ID"] {
        std::env::remove_var(name)
    }
    let dir = tempfile::tempdir_in("/private/tmp").unwrap();
    let binary = dir.path().join("fixture");
    assert!(Command::new("rustc")
        .args(["--edition=2021", "tests/fixtures/terminal.rs", "-o"])
        .arg(&binary)
        .status()
        .unwrap()
        .success());
    if iterm {
        for tool in ToolKind::all() {
            scenario(&binary, tool, "restart", true);
        }
        return;
    }
    for case in ["native", "native-conflict"] {
        scenario(&binary, ToolKind::Claude, case, false);
    }
    scenario(&binary, ToolKind::Codex, "caller", false);
    for tool in ToolKind::all() {
        scenario(&binary, tool, "restart", false)
    }
    for case in ["draft", "approval", "wait", "rollback"] {
        scenario(&binary, ToolKind::Codex, case, false)
    }
}

struct ReadOnly;
impl CommandRunner for ReadOnly {
    fn run(&self, p: &str, a: &[String]) -> io::Result<Output> {
        if p == "ps" {
            return SystemRunner.run(p, a);
        }
        assert_eq!(p, "tmux");
        assert_eq!(a[0], "list-panes");
        Command::new("./tmux")
            .arg("-S")
            .arg(std::env::current_dir()?.join("test.sock"))
            .args(a)
            .output()
    }
}
struct NoUpdates;
impl UpdateExecutor for NoUpdates {
    fn update(&self, _: ToolKind) -> io::Result<()> {
        panic!()
    }
    fn installed(&self, _: ToolKind) -> io::Result<(String, String)> {
        Err(io::Error::other("disabled"))
    }
    fn executable(&self, _: &str) -> bool {
        false
    }
}
fn caller_probe(mode: &str) {
    assert!(matches!(mode, "direct" | "detached"));
    std::env::set_var(
        "AI_REFRESH_LOCK",
        std::env::current_dir().unwrap().join("caller.lock"),
    );
    let host = || TmuxHost {
        runner: Box::new(ReadOnly),
    };
    let rows = host().list().unwrap();
    if rows.is_empty() {
        let o = ReadOnly
            .run(
                "tmux",
                &["list-panes", "-a", "-F", "#{pane_tty}"].map(String::from),
            )
            .unwrap();
        let tty = String::from_utf8(o.stdout).unwrap();
        assert!(tty.trim().starts_with("/dev/"));
        let info = ProcInspector::system().inspect_tty(tty.trim()).unwrap();
        assert!(!info.is_empty());
        assert!(info.iter().any(|p| p.foreground));
        assert!(info
            .iter()
            .any(|p| p.exe.as_ref().is_some_and(|e| e.ends_with("/codex"))));
    }
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].caller, mode == "direct");
    let run = |protect_pane| {
        RefreshEngine::with_dependencies(
            RefreshRequest {
                reload: false,
                status_timeout: None,
                mode: RunMode::Refresh,
                target_tools: vec![ToolKind::Codex],
                wait_timeout: 1,
                protect_pane,
            },
            vec![Box::new(host())],
            Box::new(NoUpdates),
            Box::new(ProcInspector::system()),
            Box::new(SystemClock),
        )
    };
    let report = if mode == "detached" {
        assert!(matches!(run(None), Err(EngineError::HostFatal(_))));
        run(Some(rows[0].target_id.clone()))
    } else {
        run(None)
    }
    .unwrap();
    assert_eq!(
        report.instances[0].action,
        InstanceAction::Skipped(SkipReason::Caller)
    );
    fs::write(mode, "ok").unwrap();
}

struct PrivateHome(std::ffi::OsString);
impl PrivateHome {
    fn set(root: &Path) -> Self {
        let before = std::env::var_os("HOME").unwrap();
        std::env::set_var("HOME", root);
        Self(before)
    }
}
impl Drop for PrivateHome {
    fn drop(&mut self) {
        std::env::set_var("HOME", &self.0);
    }
}
