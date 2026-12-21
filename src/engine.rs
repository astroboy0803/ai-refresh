use crate::{
    host::{
        sanitize, Iterm2Host, ProcInspector, ProcessInspector, SystemRunner, TerminalHost, TmuxHost,
    },
    model::*,
    tool::{adapter, ToolAdapter},
    tools::FileLock,
};
use std::{
    io,
    path::PathBuf,
    thread,
    time::{Duration, Instant},
};
#[derive(Debug)]
pub enum EngineError {
    LockBusy(String),
    HostFatal(String),
}
pub struct RefreshEngine;
pub trait UpdateExecutor: Send + Sync {
    fn installed(&self, tool: ToolKind) -> io::Result<(String, String)>;
    fn update(&self, tool: ToolKind) -> io::Result<()>;
    fn executable(&self, path: &str) -> bool;
    fn requires_caller(&self) -> bool {
        true
    }

    fn stable(&self, _: ToolKind, real: &str) -> io::Result<String> {
        Ok(real.into())
    }
    fn previous(&self, _: &str, _: &str) -> bool {
        false
    }
}
type Image = (String, String);
mod scan;
mod update;
pub use update::SystemUpdateExecutor;
pub trait Clock: Send + Sync {
    fn sleep(&self, d: Duration);
    fn now(&self) -> Instant;
}
pub struct SystemClock;
impl Clock for SystemClock {
    fn sleep(&self, d: Duration) {
        thread::sleep(d)
    }
    fn now(&self) -> Instant {
        Instant::now()
    }
}
#[cfg(test)]
mod test;
impl RefreshEngine {
    pub fn execute(request: RefreshRequest) -> Result<RefreshReport, EngineError> {
        Self::with_dependencies(
            request,
            vec![
                Box::new(TmuxHost {
                    runner: Box::new(SystemRunner),
                }),
                Box::new(Iterm2Host {
                    runner: Box::new(SystemRunner),
                }),
            ],
            Box::new(SystemUpdateExecutor::default()),
            Box::new(ProcInspector::system()),
            Box::new(SystemClock),
        )
    }
    pub fn with_hosts(
        request: RefreshRequest,
        hosts: Vec<Box<dyn TerminalHost>>,
    ) -> Result<RefreshReport, EngineError> {
        Self::with_dependencies(
            request,
            hosts,
            Box::new(SystemUpdateExecutor::default()),
            Box::new(ProcInspector::system()),
            Box::new(SystemClock),
        )
    }
    pub fn with_dependencies(
        request: RefreshRequest,
        hosts: Vec<Box<dyn TerminalHost>>,
        updater: Box<dyn UpdateExecutor>,
        process: Box<dyn ProcessInspector>,
        clock: Box<dyn Clock>,
    ) -> Result<RefreshReport, EngineError> {
        let mut warnings = vec![];
        let mut instances = vec![];
        let mut tools = vec![];
        let started = Instant::now();
        crate::cli::phase("盤點終端機與版本");
        let hosts = hosts
            .into_iter()
            .map(std::sync::Arc::<dyn TerminalHost>::from)
            .collect::<Vec<_>>();
        let updater = std::sync::Arc::<dyn UpdateExecutor>::from(updater);
        let mut lock = None;
        if matches!(request.mode, RunMode::Refresh | RunMode::RefreshWait) {
            let path = std::env::var_os("AI_REFRESH_LOCK")
                .map(PathBuf::from)
                .unwrap_or_else(|| std::env::temp_dir().join("ai-refresh.lock"));
            lock = Some(FileLock::try_acquire(&path).map_err(|e| {
                if e.kind() == io::ErrorKind::WouldBlock {
                    EngineError::LockBusy(path.display().to_string())
                } else {
                    EngineError::HostFatal(sanitize(&e.to_string()))
                }
            })?);
        }
        let mut target = if request.target_tools.is_empty() {
            ToolKind::all().to_vec()
        } else {
            request.target_tools.clone()
        };
        target.sort();
        target.dedup();
        let status = request.mode == RunMode::Status;
        let mut scan = scan::collect(&hosts, &updater, &target, &request, started);
        warnings.append(&mut scan.warnings);
        let mut discovered = scan.rows;
        if request.reload {
            warnings.push("僅重新載入，不升級工具，無法保證帳號切換成功。".into());
        }
        discovered.sort_by_key(|x| (x.host, x.target_id.clone(), x.pid));

        let write = matches!(request.mode, RunMode::Refresh | RunMode::RefreshWait);
        if let Some(pane) = &request.protect_pane {
            let mut matches = discovered
                .iter_mut()
                .filter(|d| d.host == HostKind::Tmux && d.target_id == *pane);
            let target = matches
                .next()
                .filter(|_| matches.next().is_none())
                .ok_or_else(|| {
                    EngineError::HostFatal("protected AI pane missing or ambiguous".into())
                })?;
            target.caller = true;
        }
        if updater.requires_caller() && !discovered.iter().any(|d| d.caller && d.exe_path.is_some())
        {
            let message = "caller unresolved; specify --protect-pane %NUMBER".to_owned();
            if write {
                return Err(EngineError::HostFatal(message));
            }
            warnings.push(message);
        }
        let mut seen = std::collections::BTreeSet::new();
        discovered.retain(|d| target.contains(&d.tool) && seen.insert(d.tty.clone()));
        for &tool in &target {
            let version_pending = status && !scan.versions.contains_key(&tool);
            let old = if status {
                scan.versions.remove(&tool).flatten()
            } else {
                updater.installed(tool).ok()
            }
            .filter(valid);
            let stable = old
                .as_ref()
                .and_then(|b| {
                    if status {
                        scan.paths.remove(&tool)
                    } else {
                        updater.stable(tool, &b.1).ok()
                    }
                })
                .filter(|s| s.starts_with('/'));
            let mut next = old.clone();
            let mut success = None;
            let mut ready = vec![];
            for d in discovered.iter().filter(|d| d.tool == tool) {
                let Some(h) = hosts.iter().find(|h| h.kind() == d.host) else {
                    continue;
                };
                let tx = Transaction {
                    host: h.as_ref(),
                    proc: process.as_ref(),
                    clock: clock.as_ref(),
                    updater: updater.as_ref(),
                    d,
                };
                let state = if status {
                    scan.states
                        .get(&(d.host, d.pid))
                        .copied()
                        .unwrap_or(SessionState::Unknown)
                } else if d.caller || d.exe_path.is_none() {
                    SessionState::Unknown
                } else {
                    tx.state(d.has_children)
                };
                let mut out = InstanceOutcome {
                    location: d.location.clone(),
                    id_source: resume_args(d).map(|_| {
                        if adapter(tool).conversation_id(&d.argv).is_some() {
                            "argv".into()
                        } else {
                            "pid".into()
                        }
                    }),
                    host: d.host,
                    target_id: d.target_id.clone(),
                    tool,
                    pid: d.pid,
                    state,
                    action: InstanceAction::Inspected,
                    version_before: d.loaded_version.clone(),
                    version_after: None,
                    new_pid: None,
                    diagnostic: None,
                    manual_recovery_command: None,
                };
                if d.exe_path.is_none() {
                    out.state = SessionState::Unknown;
                    out.version_before = None;
                    out.action = Skipped(if d.caller { Caller } else { Unsupported });
                    out.diagnostic = Some("前景工具僅有身分提示，無法確認執行檔，不可重啟".into());
                } else if d.caller {
                    out.action = InstanceAction::Skipped(SkipReason::Caller)
                } else if version_pending {
                    out.state = SessionState::Unknown;
                    out.action = Skipped(Unsupported);
                    out.diagnostic = Some("版本查詢未完成".into());
                } else if status && !scan.states.contains_key(&(d.host, d.pid)) {
                    out.action = Skipped(Unsupported);
                    out.diagnostic = Some("未能確認畫面，已略過".into());
                } else if !status {
                    crate::cli::phase("複核程序與閒置狀態");
                    match tx.prepare(&request, &mut out, old.as_ref(), stable.as_deref()) {
                        Ok(snapshot) => ready.push((tx, snapshot, instances.len())),
                        Err(reason) => out.action = InstanceAction::Skipped(reason),
                    }
                }
                instances.push(out);
            }
            if write
                && !request.reload
                && !ready.is_empty()
                && ready.iter().all(|(_, s, _)| Some(&s.old) == old.as_ref())
            {
                crate::cli::phase("更新工具版本");
                next = if updater.installed(tool).ok() == old && updater.update(tool).is_ok() {
                    updater
                        .installed(tool)
                        .ok()
                        .filter(valid)
                        .filter(|n| {
                            old.as_ref().is_some_and(|b| {
                                same_source(tool, b, n) && version(&n.0) >= version(&b.0)
                            })
                        })
                        .filter(|n| updater.stable(tool, &n.1).ok() == stable)
                } else {
                    None
                };
                success = Some(next.is_some());
            }
            for out in instances.iter_mut().filter(|o| o.tool == tool) {
                out.version_after = next.as_ref().map(|n| n.0.clone());
            }
            for (tx, snapshot, index) in ready {
                crate::cli::phase("確認重啟與續接");
                let o = &mut instances[index];
                o.action = match &next {
                    None => InstanceAction::Skipped(SkipReason::ToolUpdateFailed),
                    Some(n) if !request.reload && n.0 == snapshot.old.0 => {
                        InstanceAction::Skipped(SkipReason::UpToDate)
                    }
                    Some(_) if !write => InstanceAction::WouldRestart,
                    Some(n) => tx.safe_restart(&snapshot, n, o),
                };
            }
            tools.push(ToolVersionSummary {
                tool,
                before: old.map(|b| b.0),
                after: next.map(|b| b.0),
                binary_path: stable,
                update_succeeded: success,
                error: (success == Some(false)).then(|| "update or version check failed".into()),
            });
        }
        instances.sort_by_key(|o| (o.host, o.target_id.clone(), o.pid));
        drop(lock);
        let mut report = RefreshReport {
            schema_version: 1,
            mode: request.mode,
            target_tools: target,
            tools,
            instances,
            summary: ReportCounts::default(),
            warnings,
        };
        report.recompute_counts();
        Ok(report)
    }
}
use crate::host::ProcessInfo;
use InstanceAction::*;
use SkipReason::*;
fn valid(i: &Image) -> bool {
    version(&i.0).is_some() && i.1.starts_with('/')
}
struct Transaction<'a> {
    host: &'a dyn TerminalHost,
    proc: &'a dyn ProcessInspector,
    clock: &'a dyn Clock,
    updater: &'a dyn UpdateExecutor,
    d: &'a DiscoveredInstance,
}
fn resume_args(d: &DiscoveredInstance) -> Option<(String, Vec<String>)> {
    let a = adapter(d.tool);
    let mut argv = d.argv.clone();
    let explicit = a.conversation_id(&argv);
    match &d.binding {
        PidBinding::Ambiguous => None,
        PidBinding::Missing => Some((explicit?, argv)),
        PidBinding::Unique(mapped) => {
            if explicit.is_none() {
                if argv.is_empty() {
                    return None;
                }
                let flag = match d.tool {
                    ToolKind::Codex => "resume",
                    ToolKind::Agy => "--conversation",
                    ToolKind::Claude => "--resume",
                };
                argv.extend([flag.into(), mapped.clone()]);
            }
            (a.conversation_id(&argv).as_ref() == Some(mapped)).then(|| (mapped.clone(), argv))
        }
    }
}
struct Snapshot {
    argv: Vec<String>,
    shell: ProcessInfo,
    old: Image,
    stable: String,
    id: String,
    cmd: String,
}
impl Transaction<'_> {
    fn state(&self, children: bool) -> SessionState {
        adapter(self.d.tool).classify(
            &self.host.capture(&self.d.target_id).unwrap_or_default(),
            children,
        )
    }
    fn foreground(&self) -> Option<(ProcessInfo, Vec<ProcessInfo>)> {
        let rows = self.proc.inspect_tty(&self.d.tty).ok()?;
        let mut fg = rows.iter().filter(|p| p.tty == self.d.tty && p.foreground);
        let p = fg.next()?.clone();
        if fg.next().is_some() || !self.proc.is_alive(p.pid) {
            return None;
        }
        Some((p, rows))
    }
    fn check(&self, out: &mut InstanceOutcome) -> Result<(ProcessInfo, bool), SkipReason> {
        let d = self.d;
        if !self.host.bound(&d.target_id, &d.tty) {
            out.diagnostic = Some("terminal binding not confirmed".into());
            return Err(Unsupported);
        }
        let rows = self.host.lookup(&d.target_id).map_err(|_| Unsupported)?;
        let mut matches = rows.iter().filter(|x| x.target_id == d.target_id);
        let x = matches.next().ok_or(Exited)?;
        if x.caller {
            return Err(Caller);
        }
        if matches.next().is_some()
            || x.host != d.host
            || x.tool != d.tool
            || x.pid != d.pid
            || x.tty != d.tty
            || x.cwd != d.cwd
            || x.binding != d.binding
            || x.argv != d.argv
            || x.exe_path != d.exe_path
            || x.loaded_version != d.loaded_version
        {
            return Err(Exited);
        }
        let (p, rows) = self.foreground().ok_or_else(|| {
            out.diagnostic = Some("foreground process not unique or missing".into());
            Unsupported
        })?;
        if p.pid != d.pid
            || p.loaded_version != d.loaded_version
            || p.exe != d.exe_path
            || p.binding != d.binding
            || p.argv != d.argv
            || p.cwd != d.cwd
        {
            return Err(Exited);
        }
        let parent = rows
            .into_iter()
            .find(|q| {
                q.pid == p.ppid
                    && q.pid > 1
                    && !q.argv.is_empty()
                    && q.argv
                        .iter()
                        .skip(1)
                        .all(|a| matches!(a.as_str(), "-i" | "-l" | "-il" | "-li" | "--login"))
                    && q.tty == d.tty
                    && !q.foreground
                    && !q.exe_deleted
                    && matches!(
                        q.exe.as_deref(),
                        Some(
                            "/bin/bash" | "/bin/zsh" | "/bin/sh" | "/usr/bin/bash" | "/usr/bin/zsh"
                        )
                    )
            })
            .ok_or_else(|| {
                out.diagnostic = Some("parent shell not verified".into());
                Unsupported
            })?;
        let screen = self.host.capture(&d.target_id).unwrap_or_default();
        out.state =
            adapter(d.tool).classify(&screen, x.has_children || !p.active_children.is_empty());
        if out.state != SessionState::Idle {
            return Err(NotIdle(out.state));
        }
        Ok((
            parent,
            d.tool == ToolKind::Claude && crate::tool::restart_footer(&screen),
        ))
    }
    fn prepare(
        &self,
        r: &RefreshRequest,
        out: &mut InstanceOutcome,
        old: Option<&Image>,
        stable: Option<&str>,
    ) -> Result<Snapshot, SkipReason> {
        let d = self.d;
        let a = adapter(d.tool);
        let (id, argv) = resume_args(d).ok_or(MissingConversationId)?;
        let cwd = d
            .cwd
            .as_deref()
            .filter(|s| s.starts_with('/'))
            .ok_or(MissingCwd)?;
        let stable = stable.ok_or(Unsupported)?;
        let cmd = a
            .resume_command(stable, &argv, &id, cwd)
            .map_err(|_| Unsupported)?;
        let old = old.ok_or(Unsupported)?;
        if d.exe_deleted
            || d.exe_path.as_ref() != Some(&old.1)
            || d.loaded_version.as_ref().is_some_and(|v| v != &old.0)
        {
            let loaded = (
                d.loaded_version.clone().ok_or(Unsupported)?,
                d.exe_path.clone().ok_or(Unsupported)?,
            );
            if !valid(&loaded)
                || !(loaded.1.contains("/Caskroom/")
                    || loaded.1.contains("/.local/share/claude/versions/"))
                || !same_source(d.tool, &loaded, old)
                || version(&loaded.0) >= version(&old.0)
            {
                return Err(Unsupported);
            }
        }
        if matches!(
            out.state,
            SessionState::Unknown | SessionState::AwaitingApproval
        ) || out.state == SessionState::Busy && r.mode != RunMode::RefreshWait
        {
            return Err(NotIdle(out.state));
        }
        let deadline = self.clock.now() + Duration::from_secs(r.wait_timeout.min(3600));
        let shell = loop {
            match self.check(out) {
                Err(NotIdle(SessionState::Busy)) if r.mode == RunMode::RefreshWait => {
                    let left = deadline.saturating_duration_since(self.clock.now());
                    if left.is_zero() {
                        return Err(WaitTimeout);
                    }
                    crate::cli::phase("等待工具閒置");
                    self.clock.sleep(left.min(Duration::from_secs(2)));
                }
                result => break result?.0,
            }
        };
        let mut image = old.clone();
        if let Some(v) = &d.loaded_version {
            image.0 = v.clone();
            image.1 = d.exe_path.clone().ok_or(Unsupported)?
        }

        Ok(Snapshot {
            argv,
            shell,
            old: image,
            stable: stable.into(),
            id,
            cmd,
        })
    }
    fn shell_ready(&self, s: &Snapshot) -> bool {
        let d = self.d;
        if !self.host.bound(&d.target_id, &d.tty) || self.proc.is_alive(d.pid) {
            return false;
        }
        let Some((p, rows)) = self.foreground() else {
            return false;
        };
        p.pid == s.shell.pid
            && p.ppid == s.shell.ppid
            && p.exe == s.shell.exe
            && p.argv == s.shell.argv
            && !p.exe_deleted
            && p.active_children.is_empty()
            && !rows.iter().any(|x| x.pid == d.pid || x.ppid == p.pid)
    }
    fn launch(&self, s: &Snapshot, cmd: &str, image: &Image, recovery: bool) -> Option<u32> {
        let d = self.d;
        if !self.shell_ready(s) {
            return None;
        }
        self.clock.sleep(Duration::from_millis(250));
        if !self.shell_ready(s) {
            return None;
        }
        self.host.deliver(&d.target_id, &d.tty, cmd, false).ok()?;
        self.verify(s, image, false, recovery)
    }
    fn verify(
        &self,
        s: &Snapshot,
        image: &Image,
        native: bool,
        cmd_is_recovery: bool,
    ) -> Option<u32> {
        let d = self.d;
        let end = self.clock.now() + Duration::from_secs(20);
        let mut candidate = None;
        while self.clock.now() < end {
            if let Some((p, _)) = self.foreground() {
                if p.pid != s.shell.pid {
                    let a = adapter(d.tool);
                    let screen = self.host.capture(&d.target_id).ok()?;
                    if native && p.pid == d.pid && p.exe == d.exe_path && candidate.is_none() {
                        self.clock.sleep(Duration::from_millis(250));
                        continue;
                    }
                    let actual = a.conversation_id(&p.argv);
                    let bound = matches!(&p.binding,PidBinding::Unique(found) if found==&s.id);
                    if (!native && p.pid == d.pid)
                        || (native
                            && (p.loaded_version.as_ref() != Some(&image.0)
                                || (p.pid != d.pid && self.proc.is_alive(d.pid))))
                        || p.ppid != s.shell.pid
                        || p.exe_deleted
                        || p.exe.as_ref() != Some(&image.1)
                        || p.cwd != d.cwd
                        || (actual.as_ref() != Some(&s.id)
                            && !(native && actual.is_none() && bound && p.argv.len() == 1))
                        || matches!(&p.binding, PidBinding::Ambiguous)
                        || matches!(&p.binding,PidBinding::Unique(found) if found!=&s.id)
                        || p.loaded_version.as_ref().is_some_and(|v| v != &image.0)
                        || a.detect_error(&screen).is_some()
                    {
                        return None;
                    }
                    match candidate {
                        None => candidate = Some((p.pid, self.clock.now())),
                        Some((pid, _)) if pid != p.pid => return None,
                        Some((pid, start))
                            if self.clock.now().duration_since(start) >= Duration::from_secs(2)
                                && !screen.trim().is_empty()
                                && (!matches!(d.binding, PidBinding::Unique(_))
                                    || p.binding == d.binding) =>
                        {
                            if !self.host.bound(&d.target_id, &d.tty) || !self.proc.is_alive(pid) {
                                return None;
                            }
                            let verified = if image == &s.old && cmd_is_recovery {
                                self.updater.previous(&image.1, &image.0)
                            } else {
                                self.updater.installed(d.tool).ok().as_ref() == Some(image)
                            };
                            return verified.then_some(pid);
                        }
                        _ => (),
                    }
                } else if candidate.is_some() {
                    return None;
                }
            } else {
                candidate = None
            }
            self.clock.sleep(Duration::from_millis(250));
        }
        None
    }
    fn safe_restart(&self, s: &Snapshot, next: &Image, o: &mut InstanceOutcome) -> InstanceAction {
        let d = self.d;
        if self.updater.stable(d.tool, &next.1).ok().as_ref() != Some(&s.stable)
            || self.updater.installed(d.tool).ok().as_ref() != Some(next)
            || !self.host.bound(&d.target_id, &d.tty)
        {
            o.diagnostic = Some("installation or terminal binding changed".into());
            return Skipped(Unsupported);
        }
        let offered = match self.check(o) {
            Err(reason) => return Skipped(reason),
            Ok((p, _))
                if p.pid != s.shell.pid || p.exe != s.shell.exe || p.argv != s.shell.argv =>
            {
                o.diagnostic = Some("parent shell changed".into());
                return Skipped(Unsupported);
            }
            Ok((_, offered)) => offered,
        };
        if offered && native_claude(d, next) {
            o.manual_recovery_command = Some(s.cmd.clone());
            o.diagnostic = Some("native restart unverified; no retry".into());
            if self
                .host
                .deliver(&d.target_id, &d.tty, "/restart", true)
                .is_ok()
            {
                if let Some(pid) = self.verify(s, next, true, false) {
                    o.new_pid = Some(pid);
                    o.manual_recovery_command = None;
                    o.diagnostic = None;
                    return RestartedVerified;
                }
            }
            return FailedVerification;
        }
        o.manual_recovery_command = Some(s.cmd.clone());
        o.diagnostic = Some("exit or shell handoff failed".into());
        if self
            .host
            .deliver(&d.target_id, &d.tty, adapter(d.tool).exit_sequence(), true)
            .is_err()
        {
            return FailedExitTimeout;
        }
        let end = self.clock.now() + Duration::from_secs(15);
        while !self.shell_ready(s) {
            if self.clock.now() >= end {
                return FailedExitTimeout;
            }
            self.clock.sleep(Duration::from_millis(250));
        }
        o.diagnostic = Some("resume verification failed".into());
        if self.updater.stable(d.tool, &next.1).ok().as_ref() != Some(&s.stable)
            || self.updater.installed(d.tool).ok().as_ref() != Some(next)
        {
            return FailedVerification;
        }
        if let Some(pid) = self.launch(s, &s.cmd, next, false) {
            o.new_pid = Some(pid);
            o.manual_recovery_command = None;
            o.diagnostic = None;
            return RestartedVerified;
        }
        if !d.exe_deleted
            && s.old.1 != next.1
            && self.shell_ready(s)
            && self.updater.executable(&s.old.1)
            && self.updater.previous(&s.old.1, &s.old.0)
        {
            if let Ok(cmd) = adapter(d.tool).resume_command(
                &s.old.1,
                &s.argv,
                &s.id,
                d.cwd.as_deref().unwrap_or_default(),
            ) {
                if let Some(pid) = self.launch(s, &cmd, &s.old, true) {
                    o.new_pid = Some(pid);
                    o.version_after = Some(s.old.0.clone());
                    return RecoveredToPreviousVersion;
                }
            }
        }
        FailedVerification
    }
}

fn native_claude(d: &DiscoveredInstance, next: &Image) -> bool {
    let Some(loaded) = d.loaded_version.as_deref().and_then(version) else {
        return false;
    };
    let Some(path) = d.exe_path.as_deref() else {
        return false;
    };
    let native = |p: &str| {
        p.contains("/.local/share/claude/versions/")
            || p.contains("/Caskroom/claude-code/")
            || p.contains("/Caskroom/claude-code@latest/")
    };
    d.tool == ToolKind::Claude
        && loaded >= [2, 1, 288]
        && version(&next.0) > Some(loaded)
        && native(path)
        && native(&next.1)
        && std::env::var_os("WSL_DISTRO_NAME").is_none()
        && std::env::var_os("WSL_INTEROP").is_none()
        && (cfg!(target_os = "macos")
            || (cfg!(target_os = "linux")
                && std::fs::read_to_string("/proc/sys/kernel/osrelease")
                    .is_ok_and(|s| !s.to_lowercase().contains("microsoft"))))
}
fn version(s: &str) -> Option<[u64; 3]> {
    let mut parts = s.split('.');
    let mut numbers = [0; 3];
    for n in &mut numbers {
        let part = parts.next()?;
        if !part.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        *n = part.parse().ok()?
    }
    parts.next().is_none().then_some(numbers)
}
fn same_source(tool: ToolKind, a: &Image, b: &Image) -> bool {
    let versions = "/.local/share/claude/versions/";
    if a.1.contains(versions) || b.1.contains(versions) {
        return tool == ToolKind::Claude
            && a.1
                .split_once(versions)
                .zip(b.1.split_once(versions))
                .is_some_and(|((x, av), (y, bv))| x == y && av == a.0 && bv == b.0);
    }
    if !a.1.contains("/Caskroom/") && !b.1.contains("/Caskroom/") {
        return true;
    }
    fn source(tool: ToolKind, img: &Image) -> Option<(&str, &str, &str)> {
        let (prefix, rest) = img.1.split_once("/Caskroom/")?;
        let (name, rest) = rest.split_once('/')?;
        let (directory, file) = rest.split_once('/')?;
        if directory.split(',').next()? != img.0
            || file.split('/').any(|p| matches!(p, "" | "." | ".."))
        {
            return None;
        }
        update::plan(tool, tool.name(), &img.1).ok()?;
        Some((prefix, name, file))
    }
    source(tool, a)
        .zip(source(tool, b))
        .is_some_and(|(x, y)| x == y)
}
