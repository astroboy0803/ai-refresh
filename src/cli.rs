use crate::{
    engine::{EngineError, RefreshEngine},
    model::*,
};
use clap::{Parser, ValueEnum};
use std::io::Write;
#[derive(Parser)]
#[command(name = "ai-refresh", version, about = "盤點或安全更新終端機 AI CLI")]
struct Args {
    tool: Option<String>,
    /// 排除指定的 tmux AI pane，無法自動定位呼叫者時必須指定
    #[arg(long,value_name="%NUMBER",value_parser=parse_pane)]
    protect_pane: Option<String>,
    #[arg(long,conflicts_with_all=["dry_run","wait","wait_timeout"])]
    status: bool,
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
    err: &mut impl Write,
) -> i32 {
    run_with_args(args, RefreshEngine::execute, out, err)
}
pub fn run_with_args(
    args: impl IntoIterator<Item = std::ffi::OsString>,
    execute: impl FnOnce(RefreshRequest) -> Result<RefreshReport, EngineError>,
    out: &mut impl Write,
    err: &mut impl Write,
) -> i32 {
    let (request, format) = match parse(args.into_iter().collect(), out, err) {
        Ok(pair) => pair,
        Err(code) => return code,
    };
    finish(execute(request), format, out, err)
}
fn parse(
    args: Vec<std::ffi::OsString>,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> Result<(RefreshRequest, Format), i32> {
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
            target_tools: tool,
            protect_pane: a.protect_pane,
            wait_timeout: a.wait_timeout.unwrap_or(300),
        },
        a.format,
    ))
}
fn finish(
    result: Result<RefreshReport, EngineError>,
    format: Format,
    out: &mut dyn Write,
    err: &mut dyn Write,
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
    render(report, format, out)
}
fn render(report: RefreshReport, format: Format, out: &mut dyn Write) -> i32 {
    let mode = report.mode;
    if matches!(format, Format::Json) {
        let _ = writeln!(
            out,
            "{}",
            serde_json::to_string(&report).unwrap_or_else(|_| "{}".into())
        );
    } else {
        let _ = writeln!(out, "mode: {:?}", report.mode);
        for t in &report.tools {
            let _ = writeln!(out, "{}: {:?} -> {:?}", t.tool.name(), t.before, t.after);
        }
        for i in &report.instances {
            let _ = writeln!(
                out,
                "{:?} {} {} pid={} loaded={} {:?} {:?}",
                i.host,
                i.target_id,
                i.tool.name(),
                i.pid,
                i.version_before.as_deref().unwrap_or("unknown"),
                i.state,
                i.action
            );
            if let Some(reason) = &i.diagnostic {
                let _ = writeln!(out, "{reason}");
            }
            if let Some(c) = &i.manual_recovery_command {
                let _ = writeln!(out, "recovery: {c}");
            }
        }
        let _ = writeln!(
            out,
            "total={} restarted={} skipped={} failed={} recovered={}",
            report.summary.total,
            report.summary.restarted,
            report.summary.skipped,
            report.summary.failed,
            report.summary.recovered
        );
        for w in &report.warnings {
            let _ = writeln!(out, "warning: {w}");
        }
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
