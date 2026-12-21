use crate::{
    engine::{EngineError, RefreshEngine},
    model::*,
};
use clap::{Parser, ValueEnum};
use std::{
    io::{IsTerminal, Write},
    sync::mpsc,
    time::{Duration, Instant},
};
thread_local! {
    static PROGRESS: std::cell::RefCell<Option<mpsc::Sender<&'static str>>> = const { std::cell::RefCell::new(None) };
    static TRACE: std::cell::RefCell<Option<Vec<(&'static str,Instant)>>> = const { std::cell::RefCell::new(None) };
}
pub(crate) fn phase(message: &'static str) {
    TRACE.with_borrow_mut(|trace| {
        if let Some(stages) = trace {
            if stages.last().is_none_or(|(name, _)| *name != message) {
                stages.push((message, Instant::now()));
            }
        }
    });
    PROGRESS.with_borrow(|slot| {
        if let Some(sender) = slot {
            let _ = sender.send(message);
        }
    });
}
#[derive(Clone, Copy)]
struct DisplayOptions {
    format: Format,
    verbose: bool,
    quiet: bool,
    reload: bool,
}

#[derive(Parser)]
#[command(name = "ai-refresh", version, about = "盤點或安全更新終端機 AI CLI")]
struct Args {
    tool: Option<String>,
    /// 排除指定的 tmux AI pane，無法自動定位呼叫者時必須指定
    #[arg(long,value_name="%NUMBER",value_parser=parse_pane)]
    protect_pane: Option<String>,
    #[arg(long,conflicts_with_all=["dry_run","wait","wait_timeout"])]
    status: bool,
    /// 盤點總時限（秒），僅用於 --status，預設 30
    #[arg(long,requires="status",value_parser=clap::value_parser!(u64).range(1..=3600))]
    timeout: Option<u64>,
    /// 不升級，安全重啟並續接原對話，無法保證帳號切換
    #[arg(long, conflicts_with = "status")]
    reload: bool,
    /// 顯示略過原因與診斷
    #[arg(long, conflicts_with = "quiet")]
    verbose: bool,
    /// 僅顯示結果
    #[arg(long)]
    quiet: bool,
    #[arg(long,conflicts_with_all=["status","wait","wait_timeout"])]
    dry_run: bool,
    #[arg(long,conflicts_with_all=["status","dry_run"])]
    wait: bool,
    #[arg(long,requires="wait",value_parser=clap::value_parser!(u64).range(1..=3600))]
    wait_timeout: Option<u64>,
    #[arg(long, value_enum, default_value = "text")]
    format: Format,
}
#[derive(Clone, Copy, ValueEnum)]
enum Format {
    Text,
    Json,
}
fn parse_pane(value: &str) -> Result<String, &'static str> {
    if value
        .strip_prefix('%')
        .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
    {
        Ok(value.into())
    } else {
        Err("expected tmux pane %NUMBER")
    }
}
pub use crate::run;
pub fn run_with(
    args: impl IntoIterator<Item = std::ffi::OsString>,
    out: &mut impl Write,
    err: &mut (impl Write + Send),
) -> i32 {
    run_interactive(
        args,
        RefreshEngine::execute,
        out,
        err,
        std::io::stderr().is_terminal(),
    )
}
pub fn run_with_args(
    args: impl IntoIterator<Item = std::ffi::OsString>,
    execute: impl FnOnce(RefreshRequest) -> Result<RefreshReport, EngineError>,
    out: &mut impl Write,
    err: &mut (impl Write + Send),
) -> i32 {
    run_interactive(args, execute, out, err, false)
}
fn run_interactive(
    args: impl IntoIterator<Item = std::ffi::OsString>,
    execute: impl FnOnce(RefreshRequest) -> Result<RefreshReport, EngineError>,
    out: &mut impl Write,
    err: &mut (impl Write + Send),
    tty: bool,
) -> i32 {
    let (request, options) = match parse(args.into_iter().collect(), out, err) {
        Ok(p) => p,
        Err(n) => return n,
    };
    let start = Instant::now();
    if options.verbose && matches!(options.format, Format::Text) {
        TRACE.set(Some(vec![]));
    }
    let result = if tty && !options.quiet && matches!(options.format, Format::Text) {
        let (tx, rx) = mpsc::channel::<&'static str>();
        let _ = write!(err, "\r\x1b[2K開始盤點  0 秒");
        let _ = err.flush();
        std::thread::scope(|scope| {
            scope.spawn(|| progress(err, rx, start));
            PROGRESS.set(Some(tx));
            struct Clear;
            impl Drop for Clear {
                fn drop(&mut self) {
                    PROGRESS.set(None)
                }
            }
            let _clear = Clear;
            execute(request)
        })
    } else {
        execute(request)
    };
    let elapsed = start.elapsed();
    if let Some(stages) = TRACE.take().filter(|_| result.is_ok()) {
        for (stage, at) in stages {
            let _ = writeln!(
                out,
                "+{:.3} 秒  {stage}",
                at.duration_since(start).as_secs_f64()
            );
        }
    }
    finish(result, options, out, err, elapsed)
}
fn progress(err: &mut dyn Write, rx: mpsc::Receiver<&'static str>, start: Instant) {
    let mut stage = "開始盤點";
    loop {
        let next = Duration::from_secs(start.elapsed().as_secs() + 1);
        match rx.recv_timeout(next.saturating_sub(start.elapsed())) {
            Ok(new) if stage == new => continue,
            Ok(new) => stage = new,
            Err(mpsc::RecvTimeoutError::Timeout) => (),
            Err(_) => break,
        }
        let _ = write!(err, "\r\x1b[2K{stage}  {} 秒", start.elapsed().as_secs());
        let _ = err.flush();
    }
    let _ = write!(err, "\r\x1b[2K");
    let _ = err.flush();
}
fn parse(
    args: Vec<std::ffi::OsString>,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> Result<(RefreshRequest, DisplayOptions), i32> {
    let a = match Args::try_parse_from(args) {
        Ok(a) => a,
        Err(e) => {
            let _ = if e.use_stderr() {
                write!(err, "{e}")
            } else {
                write!(out, "{e}")
            };
            return Err(e.exit_code());
        }
    };
    let tool = match a.tool {
        Some(s) => match s.parse::<ToolKind>() {
            Ok(t) => vec![t],
            Err(_) => {
                let _ = writeln!(err, "unknown tool");
                return Err(2);
            }
        },
        None => ToolKind::all().to_vec(),
    };
    let mode = if a.status {
        RunMode::Status
    } else if a.dry_run {
        RunMode::DryRun
    } else if a.wait {
        RunMode::RefreshWait
    } else {
        RunMode::Refresh
    };
    Ok((
        RefreshRequest {
            mode,
            reload: a.reload,
            status_timeout: a.status.then_some(a.timeout.unwrap_or(30)),
            target_tools: tool,
            protect_pane: a.protect_pane,
            wait_timeout: a.wait_timeout.unwrap_or(300),
        },
        DisplayOptions {
            format: a.format,
            quiet: a.quiet,
            verbose: a.verbose,
            reload: a.reload,
        },
    ))
}
fn finish(
    result: Result<RefreshReport, EngineError>,
    options: DisplayOptions,
    out: &mut dyn Write,
    err: &mut dyn Write,
    elapsed: Duration,
) -> i32 {
    let report = match result {
        Ok(x) => x,
        Err(EngineError::LockBusy(p)) => {
            let _ = writeln!(err, "lock busy: {p}");
            return 15;
        }
        Err(EngineError::HostFatal(e)) => {
            let _ = writeln!(err, "{e}");
            return 1;
        }
    };
    render(report, options, out, elapsed)
}
fn render(
    report: RefreshReport,
    options: DisplayOptions,
    out: &mut dyn Write,
    elapsed: Duration,
) -> i32 {
    let mode = report.mode;
    if matches!(options.format, Format::Json) {
        let _ = writeln!(
            out,
            "{}",
            serde_json::to_string(&report).unwrap_or_else(|_| "{}".into())
        );
    } else {
        table(&report, options, out, elapsed, columns(libc::STDOUT_FILENO))
    }
    if mode == RunMode::Status || mode == RunMode::DryRun {
        return 0;
    }
    if report.summary.failed > 0 || report.summary.recovered > 0 {
        return 12;
    }
    if report
        .tools
        .iter()
        .any(|t| t.update_succeeded == Some(false))
    {
        return 11;
    }
    if report.instances.iter().any(|o|matches!(o.action,InstanceAction::Skipped(ref reason) if !matches!(reason,SkipReason::Caller|SkipReason::UpToDate))) {
        return 10;
    }
    0
}
pub fn exit_code_to_exitcode(n: i32) -> std::process::ExitCode {
    std::process::ExitCode::from(n as u8)
}

fn columns(fd: libc::c_int) -> usize {
    let mut size = libc::winsize {
        ws_row: 0,
        ws_col: 0,
        ws_xpixel: 0,
        ws_ypixel: 0,
    };
    // ioctl writes only to the local winsize. Redirected output keeps full fields.
    if unsafe { libc::ioctl(fd, libc::TIOCGWINSZ, &mut size) } == 0 && size.ws_col > 0 {
        size.ws_col as usize
    } else {
        usize::MAX
    }
}
fn width(s: &str) -> usize {
    s.chars().map(|c| if c.is_ascii() { 1 } else { 2 }).sum()
}
fn clean(s: &str) -> String {
    s.chars().filter(|c| !c.is_control()).collect()
}
fn shorten(s: &str, n: usize) -> String {
    if width(s) <= n {
        return s.into();
    }
    let mut prefix = String::new();
    for c in s.chars() {
        if width(&prefix) + 2 + if c.is_ascii() { 1 } else { 2 } > n {
            break;
        }
        prefix.push(c)
    }
    prefix.push('…');
    prefix
}
fn table(
    r: &RefreshReport,
    options: DisplayOptions,
    out: &mut dyn Write,
    elapsed: Duration,
    cols: usize,
) {
    let mode = match r.mode {
        RunMode::Status => "唯讀盤點",
        RunMode::DryRun if options.reload => "重新載入預演",
        RunMode::DryRun => "更新預演",
        RunMode::RefreshWait if options.reload => "等待重新載入",
        RunMode::RefreshWait => "等待更新",
        RunMode::Refresh if options.reload => "重新載入",
        RunMode::Refresh => "更新",
    };
    let narrow = cols < 90;
    if !options.quiet || narrow {
        let mut line = if options.quiet {
            "安裝".to_string()
        } else {
            format!("{mode}  安裝版本")
        };
        for t in &r.tools {
            let entry = format!(
                "{} {}",
                t.tool.name(),
                clean(t.after.as_deref().or(t.before.as_deref()).unwrap_or("未知"))
            );
            if width(&line) + width(&entry) + 2 > cols {
                let _ = writeln!(out, "{line}");
                line.clear()
            } else {
                line.push_str("  ")
            }
            line.push_str(&entry);
        }
        let _ = writeln!(out, "{line}");
    }
    let mut rows = vec![[
        "終端機位置".into(),
        "工具".into(),
        "實際版本".into(),
        "安裝版本".into(),
        "狀態".into(),
        "處置".into(),
    ]];
    for (index, i) in r.instances.iter().enumerate() {
        let loc = match i.host {
            HostKind::Tmux if narrow => format!(
                "{} {}",
                i.target_id,
                shorten(i.location.as_deref().unwrap_or(""), 10)
            ),
            HostKind::Iterm2 if narrow => format!(
                "iT{}-{}",
                index + 1,
                i.target_id
                    .chars()
                    .rev()
                    .take(8)
                    .collect::<Vec<_>>()
                    .into_iter()
                    .rev()
                    .collect::<String>()
            ),
            HostKind::Tmux => format!("tmux {}", i.location.as_ref().unwrap_or(&i.target_id)),
            HostKind::Iterm2 => format!("iTerm2 {}", i.target_id),
        };
        let installed = r
            .tools
            .iter()
            .find(|t| t.tool == i.tool)
            .and_then(|t| t.after.as_deref().or(t.before.as_deref()))
            .unwrap_or("未知");
        let state = match i.state {
            SessionState::Idle => "閒置",
            SessionState::Busy => "忙碌",
            SessionState::AwaitingApproval => "待授權",
            SessionState::Unknown => "未知",
        };
        use InstanceAction::*;
        let action = match &i.action {
            Inspected => "已盤點",
            WouldRestart => "預計重啟",
            RestartedVerified => "已驗證重啟",
            RecoveredToPreviousVersion => "已復原",
            Skipped(SkipReason::Caller) => "保護呼叫者",
            Skipped(SkipReason::Unsupported) => "不可重啟",
            Skipped(SkipReason::UpToDate) => "已是最新版",
            Skipped(_) => "略過",
            FailedExitTimeout => "退出逾時",
            FailedVerification => "驗證失敗",
        };
        rows.push([
            clean(&loc),
            i.tool.name().into(),
            clean(i.version_before.as_deref().unwrap_or("未知")),
            clean(installed),
            state.into(),
            action.into(),
        ]);
    }
    let fields: &[usize] = if narrow {
        &[0, 1, 2, 4, 5]
    } else {
        &[0, 1, 2, 3, 4, 5]
    };
    let gap = if narrow { 1 } else { 2 };
    let mut widths: [usize; 6] =
        std::array::from_fn(|j| rows.iter().map(|row| width(&row[j])).max().unwrap());
    for j in [0, 2, 3] {
        let total = fields.iter().map(|&k| widths[k]).sum::<usize>() + gap * (fields.len() - 1);
        if total > cols && fields.contains(&j) {
            widths[j] = widths[j].saturating_sub(total - cols).max(10)
        }
    }
    for row in rows {
        for &j in fields {
            let value = shorten(&row[j], widths[j]);
            let _ = write!(out, "{value}");
            if j != 5 {
                let _ = write!(out, "{:n$}", "", n = widths[j] - width(&value) + gap);
            }
        }
        let _ = writeln!(out);
    }
    for i in &r.instances {
        if options.verbose {
            let _ = writeln!(
                out,
                "{} {} {} {} PID {}　身分來源 {}　{:?}",
                clean(&i.target_id),
                clean(i.location.as_deref().unwrap_or("")),
                clean(i.version_before.as_deref().unwrap_or("未知")),
                i.tool.name(),
                i.pid,
                clean(i.id_source.as_deref().unwrap_or("未知")),
                i.action
            );
        }
        if let Some(reason) = &i.diagnostic {
            if options.verbose
                || matches!(
                    i.action,
                    InstanceAction::FailedExitTimeout | InstanceAction::FailedVerification
                )
            {
                let _ = writeln!(out, "診斷　{}", clean(reason));
            }
        }
        if let Some(c) = &i.manual_recovery_command {
            let _ = writeln!(out, "手動復原　{}", clean(c));
        }
    }
    for w in &r.warnings {
        if !options.quiet || w.contains("逾時") {
            let message = match w.as_str() {
                "caller unresolved; specify --protect-pane %NUMBER" => {
                    "無法辨識呼叫者，請指定 --protect-pane %NUMBER"
                }
                "iTerm2 unavailable; check Automation permission" => {
                    "無法連線 iTerm2，請檢查自動化權限"
                }
                "iTerm2 not running or no sessions" => "iTerm2 未執行或沒有工作階段",
                "tmux unavailable" => "無法連線 tmux",
                _ => w,
            };
            let _ = writeln!(out, "注意　{}", clean(message));
        }
    }
    let s = &r.summary;
    if narrow {
        let _ = writeln!(
            out,
            "共 {} 重啟 {} 略過 {} 失敗 {} 復原 {} 耗時 {:.2} 秒",
            s.total,
            s.restarted,
            s.skipped,
            s.failed,
            s.recovered,
            elapsed.as_secs_f64()
        );
        return;
    }
    let _ = writeln!(
        out,
        "共 {} 個　重啟 {}　略過 {}　失敗 {}　復原 {}　耗時 {:.2} 秒",
        s.total,
        s.restarted,
        s.skipped,
        s.failed,
        s.recovered,
        elapsed.as_secs_f64()
    );
}

#[cfg(test)]
mod test;
