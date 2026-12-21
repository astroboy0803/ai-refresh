use crate::model::{DiscoveredInstance, HostKind, PidBinding, ToolKind};
use std::{
    io,
    process::{Command, Output},
};
pub trait CommandRunner: Send + Sync {
    fn supports_iterm(&self) -> bool {
        cfg!(target_os = "macos")
    }
    #[cfg(target_os = "linux")]
    fn stat(&self, pid: u32) -> io::Result<String> {
        std::fs::read_to_string(format!("/proc/{pid}/stat"))
    }

    fn run(&self, program: &str, args: &[String]) -> io::Result<Output>;
}
pub struct SystemRunner;
impl CommandRunner for SystemRunner {
    fn run(&self, p: &str, a: &[String]) -> io::Result<Output> {
        crate::tools::read_output(Command::new(p).args(a))
    }
}
pub trait TerminalHost: Send + Sync {
    fn bound(&self, _: &str, _: &str) -> bool {
        false
    }
    fn deliver(&self, id: &str, tty: &str, c: &str, exit: bool) -> io::Result<()> {
        if !self.bound(id, tty) {
            return Err(io::Error::other("target changed"));
        }
        if exit {
            self.send_keys(id, c)
        } else {
            self.send_command(id, c)
        }
    }
    fn kind(&self) -> HostKind;
    fn list(&self) -> io::Result<Vec<DiscoveredInstance>>;
    fn scan(&self, _: &Round) -> io::Result<Vec<DiscoveredInstance>> {
        self.list()
    }
    fn lookup(&self, _: &str) -> io::Result<Vec<DiscoveredInstance>> {
        self.list()
    }
    fn capture(&self, id: &str) -> io::Result<String>;
    fn send_keys(&self, id: &str, keys: &str) -> io::Result<()>;
    fn send_command(&self, id: &str, cmd: &str) -> io::Result<()>;
}
pub trait ProcessInspector: Send + Sync {
    fn inspect_tty(&self, tty: &str) -> io::Result<Vec<ProcessInfo>>;
    fn is_alive(&self, pid: u32) -> bool;
}
#[derive(Clone, Debug)]
pub struct ProcessInfo {
    pub tool_hint: Option<ToolKind>,
    pub binding: PidBinding,
    pub foreground: bool,
    pub pid: u32,
    pub ppid: u32,
    pub tty: String,
    pub argv: Vec<String>,
    pub cwd: Option<String>,
    pub exe: Option<String>,
    pub active_children: Vec<u32>,
    pub exe_deleted: bool,
    pub loaded_version: Option<String>,
}
#[derive(Clone, Debug, Default)]
pub struct CallerContext {
    pub origins: Vec<(ToolKind, String)>,
    pub pids: std::collections::BTreeSet<u32>,
    pub tmux_pane: Option<String>,
    pub iterm_session: Option<String>,
    pub tty: Option<String>,
}
impl CallerContext {
    pub fn detect() -> Self {
        Self::from_runner(&SystemRunner)
    }
    fn from_runner(runner: &dyn CommandRunner) -> Self {
        let pid = std::process::id();
        let mut pids = std::collections::BTreeSet::from([pid]);
        let mut cur = pid;
        for _ in 0..128 {
            #[cfg(target_os = "linux")]
            {
                let p = runner.stat(cur).ok().and_then(|s| {
                    let i = s.rfind(')')?;
                    s.get(i + 2..)?
                        .split_whitespace()
                        .nth(1)?
                        .parse::<u32>()
                        .ok()
                });
                if let Some(ppid) = p {
                    pids.insert(ppid);
                    if ppid <= 1 {
                        break;
                    }
                    cur = ppid
                } else {
                    break;
                }
            }
            #[cfg(target_os = "macos")]
            {
                let out = runner
                    .run(
                        "ps",
                        &["-o", "ppid=", "-p", &cur.to_string()].map(String::from),
                    )
                    .ok();
                let p = out.and_then(|o| {
                    String::from_utf8_lossy(&o.stdout)
                        .trim()
                        .parse::<u32>()
                        .ok()
                });
                if let Some(ppid) = p {
                    pids.insert(ppid);
                    if ppid <= 1 {
                        break;
                    }
                    cur = ppid
                } else {
                    break;
                }
            }
        }
        Self::with_pids(pids)
    }
    fn with_pids(pids: std::collections::BTreeSet<u32>) -> Self {
        let tty = unsafe {
            let fd = if libc::isatty(0) == 1 { 0 } else { 2 };
            let mut buf = [0; 1024];
            let p = buf.as_mut_ptr();
            if libc::ttyname_r(fd, p, buf.len()) != 0 {
                None
            } else {
                Some(std::ffi::CStr::from_ptr(p).to_string_lossy().into_owned())
            }
        };
        Self {
            origins: [
                (ToolKind::Codex, "CODEX_THREAD_ID"),
                (ToolKind::Claude, "CLAUDE_CODE_SESSION_ID"),
                (ToolKind::Agy, "AGY_CONVERSATION_ID"),
            ]
            .into_iter()
            .filter_map(|(tool, key)| Some((tool, std::env::var(key).ok()?)))
            .filter(|(_, id)| process::uuid(id))
            .collect(),
            pids,
            tmux_pane: std::env::var("TMUX_PANE").ok(),
            iterm_session: std::env::var("ITERM_SESSION_ID").ok(),
            tty,
        }
    }
    fn agent_matches(&self, tool: ToolKind, binding: &PidBinding, argv: &[String]) -> bool {
        self.origins.iter().any(|(kind, id)| {
            *kind == tool
                && (matches!(binding,PidBinding::Unique(found) if found==id)
                    || crate::tool::extract_conversation_id(tool, argv).as_ref() == Some(id))
        })
    }
    pub fn matches(&self, host: HostKind, id: &str, tty: Option<&str>, pid: u32) -> bool {
        (host == HostKind::Tmux && self.tmux_pane.as_deref() == Some(id))
            || (host == HostKind::Iterm2
                && self
                    .iterm_session
                    .as_deref()
                    .is_some_and(|x| x == id || x.split(':').last() == Some(id)))
            || tty.is_some_and(|x| self.tty.as_deref() == Some(x))
            || self.pids.contains(&pid)
    }
}
mod process;
pub use process::ProcInspector;
pub fn shell_escape_posix(s: &str) -> Result<String, &'static str> {
    if s.chars().any(char::is_control) {
        return Err("unsafe control character");
    }
    Ok(format!("'{}'", s.replace('\'', "'\\''")))
}
pub fn sanitize(s: &str) -> String {
    s.chars()
        .filter(|c| !c.is_control() || *c == '\t')
        .take(200)
        .collect()
}
pub struct TmuxHost {
    pub runner: Box<dyn CommandRunner>,
}
impl TmuxHost {
    fn terminals(&self) -> io::Result<String> {
        let output = self.runner.run(
            "tmux",
            &[
                "list-panes".into(),
                "-a".into(),
                "-F".into(),
                "#{pane_id}\t#{pane_tty}\t#{pane_pid}\t#{session_name}:#{window_index}.#{pane_index}".into(),
            ],
        )?;
        if !output.status.success() {
            return Err(io::Error::other("tmux unavailable"));
        }
        let text = String::from_utf8_lossy(&output.stdout);
        Ok(text.to_string())
    }
}
impl TerminalHost for TmuxHost {
    fn kind(&self) -> HostKind {
        HostKind::Tmux
    }
    fn list(&self) -> io::Result<Vec<DiscoveredInstance>> {
        self.lookup("")
    }
    fn scan(&self, round: &Round) -> io::Result<Vec<DiscoveredInstance>> {
        round.scan(self.kind(), &self.terminals()?, self.runner.as_ref())
    }
    fn lookup(&self, id: &str) -> io::Result<Vec<DiscoveredInstance>> {
        let text = self.terminals()?;
        let selected = text
            .lines()
            .filter(|row| id.is_empty() || row.split('\t').next() == Some(id))
            .collect::<Vec<_>>()
            .join("\n");
        inventory(
            self.kind(),
            &selected,
            &ProcInspector::system(),
            &CallerContext::from_runner(self.runner.as_ref()),
        )
    }
    fn capture(&self, id: &str) -> io::Result<String> {
        let o = self.runner.run(
            "tmux",
            &["capture-pane".into(), "-p".into(), "-t".into(), id.into()],
        )?;

        if !o.status.success() {
            return Err(io::Error::other("capture failed"));
        }
        Ok(String::from_utf8_lossy(&o.stdout).into())
    }
    fn bound(&self, id: &str, tty: &str) -> bool {
        let format = "#{pane_id}\t#{pane_tty}\t#{synchronize-panes}\t#{pane_in_mode}\t#{pane_dead}";
        let Ok(output) = self.runner.run(
            "tmux",
            &["display-message", "-p", "-t", id, format].map(String::from),
        ) else {
            return false;
        };
        let text = String::from_utf8_lossy(&output.stdout);
        output.status.success()
            && matches!(text.trim_end().split('\t').collect::<Vec<_>>().as_slice(),[pane,device,"off"|"0","0","0"] if *pane==id && *device==tty)
    }
    fn send_keys(&self, id: &str, k: &str) -> io::Result<()> {
        self.send_command(id, k)
    }
    fn send_command(&self, id: &str, c: &str) -> io::Result<()> {
        if c.chars().any(char::is_control) {
            return Err(io::Error::other("unsafe input"));
        }
        let output = self.runner.run(
            "tmux",
            &[
                "send-keys",
                "-t",
                id,
                "-l",
                "--",
                c,
                ";",
                "send-keys",
                "-t",
                id,
                "Enter",
            ]
            .map(String::from),
        )?;
        if !output.status.success() {
            return Err(io::Error::other("send failed"));
        }
        Ok(())
    }
}
fn tool_name(p: &ProcessInfo) -> Option<crate::model::ToolKind> {
    let name = p.exe.as_deref()?.rsplit('/').next()?;
    if p.exe.as_deref()?.contains("/Caskroom/codex/")
        && matches!(
            name,
            "codex-aarch64-apple-darwin"
                | "codex-x86_64-apple-darwin"
                | "codex-x86_64-unknown-linux-musl"
                | "codex-aarch64-unknown-linux-musl"
        )
    {
        return Some(crate::model::ToolKind::Codex);
    }
    if p.exe.as_deref()?.contains("/.local/share/claude/versions/")
        && p.loaded_version.as_deref() == Some(name)
    {
        return Some(ToolKind::Claude);
    }
    if name == "node" {
        let script = p.argv.get(1)?;
        return match script.rsplit('/').next()? {
            "codex.js" | "codex" => Some(crate::model::ToolKind::Codex),
            "claude" => Some(crate::model::ToolKind::Claude),
            "cli.js" if script.contains("/@anthropic-ai/claude-code/") => {
                Some(crate::model::ToolKind::Claude)
            }
            "agy" | "agy.js" => Some(crate::model::ToolKind::Agy),
            _ => None,
        };
    }
    name.parse().ok()
}
fn inventory(
    host: HostKind,
    text: &str,
    proc: &dyn ProcessInspector,
    caller: &CallerContext,
) -> io::Result<Vec<DiscoveredInstance>> {
    let mut seen = std::collections::BTreeSet::new();
    let mut out = vec![];
    for line in text.lines() {
        let fields: Vec<_> = line.split('\t').collect();
        let [id, tty, root, ..] = fields.as_slice() else {
            continue;
        };
        let Ok(root) = root.parse::<u32>() else {
            continue;
        };
        if id.is_empty() || !tty.starts_with("/dev/") || !seen.insert(*tty) {
            continue;
        }
        let rows = proc.inspect_tty(tty)?;
        if host == HostKind::Iterm2
            && rows.iter().any(|p| {
                p.tty == *tty
                    && p.exe
                        .iter()
                        .chain(p.argv.first())
                        .any(|x| x.rsplit('/').next() == Some("tmux"))
            })
        {
            continue;
        }
        let mut candidates = rows
            .iter()
            .filter(|p| p.tty == *tty && p.foreground && p.pid > 0)
            .filter_map(|p| Some((p, tool_name(p).or(p.tool_hint)?)));
        let Some((p, tool)) = candidates.next() else {
            continue;
        };
        if candidates.next().is_some() {
            continue;
        }
        let mut ancestors = std::collections::BTreeSet::new();
        let mut pid = p.pid;
        while pid != 0 && ancestors.insert(pid) {
            let Some(row) = rows.iter().find(|x| x.pid == pid) else {
                break;
            };
            pid = row.ppid;
        }
        if host == HostKind::Tmux && !ancestors.contains(&root) {
            continue;
        }
        out.push(DiscoveredInstance {
            location: fields.get(3).map(|s| sanitize(s)),
            binding: p.binding.clone(),
            host,
            target_id: id.to_string(),
            tty: tty.to_string(),
            tool,
            pid: p.pid,
            cwd: p.cwd.clone(),
            exe_path: p.exe.clone(),
            argv: p.argv.clone(),
            screen: String::new(),
            caller: caller.matches(host, id, Some(tty), p.pid)
                || caller.pids.contains(&root)
                || caller.agent_matches(tool, &p.binding, &p.argv),
            loaded_version: p.loaded_version.clone(),
            has_children: !p.active_children.is_empty(),
            exe_deleted: p.exe_deleted,
        });
    }
    Ok(out)
}
pub struct Iterm2Host {
    pub runner: Box<dyn CommandRunner>,
}
pub type ScriptIterm2Host = Iterm2Host;
const SCRIPT: &str = r#"on run argv
if application id "com.googlecode.iterm2" is not running then return ""
set wanted to last item of argv
set resultText to ""
set delim to character id 9
tell application id "com.googlecode.iterm2"
 repeat with w in windows
  repeat with t in tabs of w
   repeat with s in sessions of t
    set sid to (get unique ID of s) as text
    if wanted is "" then
     set deviceName to (get tty of s) as text
     set resultText to resultText & sid & delim & deviceName & delim & "0" & linefeed
    else if sid is wanted then
     if (count of argv) is 3 then
      if (tty of s) is not (item 1 of argv) then error "tty changed"
      set payload to item 2 of argv
      tell s to write text payload
      return "sent"
     end if
     return contents of s
    end if
   end repeat
  end repeat
 end repeat
end tell
return resultText
end run"#;
impl Iterm2Host {
    fn query(&self, id: &str) -> io::Result<String> {
        let o = self.runner.run(
            "/usr/bin/osascript",
            &["-e".into(), SCRIPT.into(), id.into()],
        )?;
        if !o.status.success() {
            return Err(io::Error::other(
                "iTerm2 unavailable; check Automation permission",
            ));
        }
        Ok(String::from_utf8_lossy(&o.stdout).into())
    }
}
impl Iterm2Host {
    fn terminals(&self) -> io::Result<String> {
        if !self.runner.supports_iterm() {
            return Ok(String::new());
        }
        let rows = self.query("")?;
        if rows.trim().is_empty() {
            return Err(io::Error::other("iTerm2 not running or no sessions"));
        }
        let text = rows;
        Ok(text.to_string())
    }
}
impl TerminalHost for Iterm2Host {
    fn kind(&self) -> HostKind {
        HostKind::Iterm2
    }
    fn list(&self) -> io::Result<Vec<DiscoveredInstance>> {
        self.lookup("")
    }
    fn scan(&self, round: &Round) -> io::Result<Vec<DiscoveredInstance>> {
        round.scan(self.kind(), &self.terminals()?, self.runner.as_ref())
    }
    fn lookup(&self, id: &str) -> io::Result<Vec<DiscoveredInstance>> {
        let text = self.terminals()?;
        let selected = text
            .lines()
            .filter(|row| id.is_empty() || row.split('\t').next() == Some(id))
            .collect::<Vec<_>>()
            .join("\n");
        inventory(
            self.kind(),
            &selected,
            &ProcInspector::system(),
            &CallerContext::from_runner(self.runner.as_ref()),
        )
    }
    fn capture(&self, id: &str) -> io::Result<String> {
        if !self.runner.supports_iterm() || id.is_empty() {
            return Err(io::Error::other("invalid session"));
        }
        self.query(id)
    }

    fn bound(&self, id: &str, tty: &str) -> bool {
        self.runner.supports_iterm()
            && self
                .query("")
                .is_ok_and(|rows| rows.lines().any(|l| l == format!("{id}\t{tty}\t0")))
    }
    fn send_keys(&self, _: &str, _: &str) -> io::Result<()> {
        Err(io::Error::other("expected tty required"))
    }
    fn send_command(&self, _: &str, _: &str) -> io::Result<()> {
        Err(io::Error::other("expected tty required"))
    }
    fn deliver(&self, id: &str, tty: &str, c: &str, _: bool) -> io::Result<()> {
        if !self.runner.supports_iterm() || c.chars().any(char::is_control) || id.is_empty() {
            return Err(io::Error::other("unsafe target"));
        }
        let o = self.runner.run(
            "/usr/bin/osascript",
            &["-e", SCRIPT, tty, c, id].map(String::from),
        )?;
        if !o.status.success() || o.stdout != b"sent\n" {
            return Err(io::Error::other("write failed"));
        }
        Ok(())
    }
}
#[cfg(test)]
mod test;

#[derive(Default)]
pub struct Round {
    #[cfg(any(test, target_os = "macos"))]
    ps: std::sync::OnceLock<io::Result<String>>,
}
impl Round {
    fn scan(
        &self,
        kind: HostKind,
        text: &str,
        runner: &dyn CommandRunner,
    ) -> io::Result<Vec<DiscoveredInstance>> {
        #[cfg(target_os = "macos")]
        {
            self.mac_inventory(kind, text, runner, process::mac_image)
        }
        #[cfg(target_os = "linux")]
        {
            inventory(
                kind,
                text,
                &ProcInspector::system(),
                &CallerContext::from_runner(runner),
            )
        }
    }
    #[cfg(any(test, target_os = "macos"))]
    fn mac_inventory(
        &self,
        kind: HostKind,
        text: &str,
        runner: &dyn CommandRunner,
        image: impl Fn(u32) -> Option<process::MacImage>,
    ) -> io::Result<Vec<DiscoveredInstance>> {
        let ps = self
            .ps
            .get_or_init(|| {
                let o = runner.run(
                    "/bin/ps",
                    &["-axwwo", "pid=,ppid=,pgid=,tpgid=,tty=,stat=,comm="].map(String::from),
                )?;
                if !o.status.success() {
                    return Err(io::Error::other("ps failed"));
                }
                Ok(String::from_utf8_lossy(&o.stdout).into_owned())
            })
            .as_ref()
            .map_err(|e| io::Error::other(e.to_string()))?;
        let parents: std::collections::HashMap<u32, u32> = ps
            .lines()
            .filter_map(|l| {
                let mut f = l.split_whitespace();
                Some((f.next()?.parse().ok()?, f.next()?.parse().ok()?))
            })
            .collect();
        let mut pids = std::collections::BTreeSet::new();
        let mut pid = std::process::id();
        while pid > 1 && pids.insert(pid) {
            pid = parents.get(&pid).copied().unwrap_or(0)
        }
        let ttys = text.lines().filter_map(|l| l.split('\t').nth(1)).collect();
        let rows = process::mac_rows(ps, &ttys, image, runner, false);
        inventory(kind, text, &Table(rows), &CallerContext::with_pids(pids))
    }
}
#[cfg(any(test, target_os = "macos"))]
struct Table(Vec<ProcessInfo>);
#[cfg(any(test, target_os = "macos"))]
impl ProcessInspector for Table {
    fn inspect_tty(&self, tty: &str) -> io::Result<Vec<ProcessInfo>> {
        Ok(self.0.iter().filter(|r| r.tty == tty).cloned().collect())
    }
    fn is_alive(&self, pid: u32) -> bool {
        self.0.iter().any(|r| r.pid == pid)
    }
}
