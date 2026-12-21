use super::*;
#[cfg(any(test, target_os = "linux"))]
use std::fs;
use std::path::PathBuf;
pub struct ProcInspector {
    pub root: PathBuf,
}
fn version(path: &str) -> Option<String> {
    let v = if let Some((_, name)) = path.split_once("/.local/share/claude/versions/") {
        name
    } else {
        path.split_once("/Caskroom/")?
            .1
            .split('/')
            .nth(1)?
            .split(',')
            .next()?
    };
    let nums: Vec<_> = v.split('.').collect();
    (nums.len() == 3
        && nums
            .iter()
            .all(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit())))
    .then(|| v.into())
}
fn arguments(raw: &[u8]) -> Option<Vec<String>> {
    std::str::from_utf8(raw.strip_suffix(&[0])?)
        .ok()
        .map(|s| s.split('\0').map(String::from).collect())
}
#[cfg(any(test, target_os = "macos"))]
pub(super) fn mac_args(raw: &[u8]) -> Option<Vec<String>> {
    let count = i32::from_ne_bytes(raw.get(..4)?.try_into().ok()?);
    if count <= 0 {
        return None;
    }
    let path = &raw[4..];
    let tail = &path[path.iter().position(|b| *b == 0)?..];
    let args = &tail[tail.iter().position(|b| *b != 0)?..];
    let end = args
        .iter()
        .enumerate()
        .filter(|(_, b)| **b == 0)
        .nth(count as usize - 1)?
        .0;
    arguments(&args[..=end])
}
#[cfg(any(test, target_os = "macos"))]
pub(super) struct MacImage {
    path: String,
    argv: Vec<String>,
    verified: bool,
}
#[cfg(any(test, target_os = "macos"))]
impl MacImage {
    pub(super) fn verified(path: String, argv: Vec<String>) -> Self {
        Self {
            path,
            argv,
            verified: true,
        }
    }
}
#[cfg(target_os = "macos")]
pub(super) fn mac_image(pid: u32) -> Option<MacImage> {
    read_image(|raw, path| {
        let mut mib = [libc::CTL_KERN, libc::KERN_PROCARGS2, pid as i32];
        let mut size = raw.len();
        // sysctl receives the capacity of raw and returns its initialized length.
        unsafe {
            let args_ok = libc::sysctl(
                mib.as_mut_ptr(),
                3,
                raw.as_mut_ptr().cast(),
                &mut size,
                std::ptr::null_mut(),
                0,
            ) == 0;
            if libc::proc_pidpath(pid as i32, path.as_mut_ptr().cast(), path.len() as u32) <= 0 {
                path.fill(0);
            }
            if !args_ok {
                size = 0;
            }
        }
        Some(size)
    })
}
#[cfg(any(test, target_os = "macos"))]
pub(super) fn read_image(
    read: impl FnOnce(&mut [u8], &mut [u8]) -> Option<usize>,
) -> Option<MacImage> {
    let mut raw = vec![0u8; 1024 * 1024];
    let mut path = [0u8; 4096];
    let size = read(&mut raw, &mut path)?;
    let raw = raw.get(..size)?;
    let argv = mac_args(raw);
    let live = std::str::from_utf8(path.split(|b| *b == 0).next()?)
        .ok()
        .filter(|p| p.starts_with('/'));
    if let (Some(path), Some(args)) = (live, argv.as_ref()) {
        return Some(MacImage::verified(path.into(), args.clone()));
    }
    // The original exec path may outlive an unlinked image. Never expose it as a live executable.
    let path = live.or_else(|| {
        let original = raw.get(4..)?;
        let original = &original[..original.iter().position(|b| *b == 0)?];
        std::str::from_utf8(original)
            .ok()
            .filter(|p| p.starts_with('/'))
    })?;
    Some(MacImage {
        path: path.into(),
        argv: argv.unwrap_or_default(),
        verified: false,
    })
}
#[cfg(any(test, target_os = "macos"))]
pub(super) fn mac_table(
    text: &str,
    tty: &str,
    image: impl Fn(u32) -> Option<MacImage>,
    runner: &dyn CommandRunner,
) -> Vec<ProcessInfo> {
    let tty = format!("/dev/{}", tty.trim_start_matches("/dev/"));
    mac_rows(
        text,
        &[tty.as_str()].into_iter().collect(),
        image,
        runner,
        true,
    )
}
#[cfg(any(test, target_os = "macos"))]
pub(super) fn mac_rows(
    text: &str,
    ttys: &std::collections::HashSet<&str>,
    image: impl Fn(u32) -> Option<MacImage>,
    runner: &dyn CommandRunner,
    fresh: bool,
) -> Vec<ProcessInfo> {
    let mut out = vec![];
    let mut pairs = vec![];
    for line in text.lines() {
        let fields: Vec<_> = line.split_whitespace().collect();
        let [pid, parent, group, fg, dev, state, command @ ..] = fields.as_slice() else {
            continue;
        };
        if state.starts_with('Z') {
            continue;
        }
        let (Ok(pid), Ok(ppid)) = (pid.parse(), parent.parse()) else {
            continue;
        };
        pairs.push((pid, ppid));
        let tty = format!("/dev/{}", dev.trim_start_matches("/dev/"));
        if !ttys.contains(tty.as_str()) {
            continue;
        }
        let foreground = group == fg && fg.parse::<u32>().is_ok_and(|g| g > 0);
        let comm = command.join(" ");
        let comm = comm.strip_suffix(" (deleted)").unwrap_or(&comm);
        let comm = comm
            .strip_prefix('(')
            .and_then(|s| s.strip_suffix(')'))
            .unwrap_or(comm);
        let name = comm.rsplit('/').next().filter(|s| !s.is_empty());
        let candidate = name.is_none_or(|n| {
            n.starts_with("codex")
                || matches!(n, "node" | "claude" | "agy" | "tmux" | "?" | "??" | "-")
                || n.starts_with(|c: char| c.is_ascii_digit())
        });
        let probe = if fresh || foreground && candidate {
            image(pid)
        } else {
            None
        };
        let verified = probe.as_ref().is_some_and(|m| m.verified);
        let (exe, argv) = probe
            .map(|m| (m.path, m.argv))
            .unwrap_or_else(|| (comm.to_string(), vec![]));
        let mut row = ProcessInfo {
            tool_hint: None,
            binding: PidBinding::Missing,
            pid,
            ppid,
            foreground,
            tty,
            argv,
            cwd: None,
            loaded_version: version(&exe),
            exe: Some(exe),
            exe_deleted: false,
            active_children: vec![],
        };
        if !verified {
            if foreground && !fresh {
                row.tool_hint = tool_name(&row).or_else(|| match name? {
                    "codex-aarch64-apple-darwin" | "codex-x86_64-apple-darwin" => {
                        Some(ToolKind::Codex)
                    }
                    n => n.parse().ok(),
                });
            }
            row.exe = (name == Some("tmux")).then(|| "tmux".into());
            row.loaded_version = None;
        }
        out.push(row);
    }
    let ids = out
        .iter()
        .filter(|p| p.foreground && tool_name(p).is_some())
        .map(|p| p.pid.to_string())
        .collect::<Vec<_>>();
    if !ids.is_empty() {
        if let Ok(o) = runner.run(
            "/usr/sbin/lsof",
            &["-nP".into(), "-p".into(), ids.join(","), "-F0fn".into()],
        ) {
            if o.status.success() {
                let files = String::from_utf8_lossy(&o.stdout);
                for chunk in files.split("\0\np") {
                    let Some((key, data)) = chunk.split_once("\0\n") else {
                        continue;
                    };
                    let Ok(pid) = key.trim_start_matches('p').parse::<u32>() else {
                        continue;
                    };
                    if let Some(row) = out.iter_mut().find(|p| p.pid == pid) {
                        fill_files(row, data)
                    }
                }
            }
        }
    }
    children(out, pairs)
}
#[cfg(any(test, target_os = "macos"))]
fn fill_files(row: &mut ProcessInfo, files: &str) {
    let pid = row.pid;
    let exe = row.exe.as_deref().unwrap_or_default();
    let records = files.split("\0\n");
    let cwd = records
        .clone()
        .find(|r| r.starts_with("fcwd\0"))
        .and_then(|r| {
            r.split('\0')
                .find_map(|x| x.strip_prefix('n').filter(|s| s.starts_with('/')))
        })
        .map(String::from);
    let paths = records
        .filter(|r| {
            r.strip_prefix('f')
                .is_some_and(|s| s.starts_with(|c: char| c.is_ascii_digit()))
        })
        .filter_map(|r| r.split('\0').find_map(|x| x.strip_prefix('n')));
    let binding = std::env::var_os("HOME")
        .map(|home| {
            if is_claude(exe) {
                return claude_session(
                    std::path::Path::new(&home),
                    pid,
                    cwd.as_deref(),
                    mac_start(pid),
                );
            }
            pid_binding(
                std::path::Path::new(&home),
                exe.rsplit('/').next().unwrap_or_default(),
                paths,
            )
        })
        .unwrap_or_default();
    row.binding = binding;
    row.cwd = cwd;
}
impl ProcInspector {
    pub fn system() -> Self {
        Self {
            root: "/proc".into(),
        }
    }
    #[cfg(any(test, target_os = "linux"))]
    pub(super) fn inspect_root(&self, tty: &str) -> io::Result<Vec<ProcessInfo>> {
        let mut out = vec![];
        let mut pairs = vec![];
        for entry in fs::read_dir(&self.root)? {
            let entry = entry?;
            let Ok(pid) = entry.file_name().to_string_lossy().parse() else {
                continue;
            };
            let base = entry.path();
            let Ok(stat) = fs::read_to_string(base.join("stat")) else {
                continue;
            };
            let Some((_, suffix)) = stat.rsplit_once(") ") else {
                continue;
            };
            let fields: Vec<_> = suffix.split_whitespace().collect();
            let [state, parent, group, _, dev, fg, ..] = fields.as_slice() else {
                continue;
            };
            let (Ok(ppid), Ok(dev)) = (parent.parse(), dev.parse::<u32>()) else {
                continue;
            };
            if *state != "Z" {
                pairs.push((pid, ppid))
            }
            let major = (dev >> 8) & 4095;
            let minor = (dev & 255) | ((dev >> 12) & 0xfff00);
            if *state == "Z"
                || !(136..=143).contains(&major)
                || tty != format!("/dev/pts/{}", (major - 136) * 256 + minor)
            {
                continue;
            }
            let argv = fs::read(base.join("cmdline"))
                .ok()
                .and_then(|b| arguments(&b))
                .unwrap_or_default();
            let link = |name: &str| {
                fs::read_link(base.join(name))
                    .ok()?
                    .into_os_string()
                    .into_string()
                    .ok()
            };
            let exe = link("exe");
            let exe_deleted = exe.as_ref().is_some_and(|s| s.ends_with(" (deleted)"));
            let exe = exe.map(|s| s.trim_end_matches(" (deleted)").to_string());
            let cwd = link("cwd").filter(|s| s.starts_with('/') && !s.ends_with(" (deleted)"));
            let binding = if exe.as_deref().is_some_and(is_claude) {
                std::env::var_os("HOME")
                    .map(|home| {
                        claude_session(
                            std::path::Path::new(&home),
                            pid,
                            cwd.as_deref(),
                            linux_start(&self.root, &fields),
                        )
                    })
                    .unwrap_or_default()
            } else {
                PidBinding::Missing
            };
            out.push(ProcessInfo {
                tool_hint: None,
                binding,
                pid,
                ppid,
                foreground: group == fg && fg.parse::<u32>().is_ok_and(|g| g > 0),
                tty: tty.into(),
                argv,
                cwd,
                loaded_version: exe.as_deref().and_then(version),
                exe,
                exe_deleted,
                active_children: vec![],
            });
        }
        Ok(children(out, pairs))
    }
}
fn children(mut rows: Vec<ProcessInfo>, pairs: Vec<(u32, u32)>) -> Vec<ProcessInfo> {
    for row in &mut rows {
        row.active_children = pairs
            .iter()
            .filter_map(|&(pid, parent)| (parent == row.pid).then_some(pid))
            .collect()
    }
    rows
}
impl ProcessInspector for ProcInspector {
    fn inspect_tty(&self, tty: &str) -> io::Result<Vec<ProcessInfo>> {
        #[cfg(target_os = "linux")]
        {
            self.inspect_root(tty)
        }
        #[cfg(target_os = "macos")]
        {
            inspect_mac(tty, &SystemRunner, mac_image)
        }
    }
    fn is_alive(&self, pid: u32) -> bool {
        #[cfg(target_os = "linux")]
        {
            self.root.join(pid.to_string()).try_exists().unwrap_or(true)
        }
        #[cfg(target_os = "macos")]
        {
            pid > 0
                && pid <= i32::MAX as u32
                && unsafe {
                    libc::kill(pid as i32, 0) == 0
                        || io::Error::last_os_error().raw_os_error() == Some(libc::EPERM)
                }
        }
    }
}

#[cfg(any(test, target_os = "macos"))]
pub(super) fn inspect_mac(
    tty: &str,
    runner: &dyn CommandRunner,
    image: impl Fn(u32) -> Option<MacImage>,
) -> io::Result<Vec<ProcessInfo>> {
    let o = runner.run(
        "/bin/ps",
        &["-axo", "pid=,ppid=,pgid=,tpgid=,tty=,stat="].map(String::from),
    )?;
    if !o.status.success() {
        return Err(io::Error::other("ps failed"));
    }
    Ok(mac_table(
        &String::from_utf8_lossy(&o.stdout),
        tty,
        image,
        runner,
    ))
}

pub(super) fn uuid(id: &str) -> bool {
    id.len() == 36
        && id.bytes().enumerate().all(|(i, b)| {
            if matches!(i, 8 | 13 | 18 | 23) {
                b == b'-'
            } else {
                b.is_ascii_hexdigit()
            }
        })
}
#[cfg(any(test, target_os = "macos"))]
pub(super) fn pid_binding<'a>(
    home: &std::path::Path,
    tool: &str,
    paths: impl Iterator<Item = &'a str>,
) -> PidBinding {
    let (dir, ext) = match tool {
        "codex" => (".codex/thread-writer-locks", "lock"),
        "agy" => (".gemini/antigravity-cli/conversations", "db"),
        _ => return PidBinding::Missing,
    };
    let base = home.join(dir);
    let mut found = None;
    for raw in paths {
        let path = std::path::Path::new(raw);
        if path.parent() != Some(&base) || path.extension().and_then(|e| e.to_str()) != Some(ext) {
            continue;
        }
        let id = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or_default();
        if !uuid(id) || found.replace(id).is_some_and(|old| old != id) {
            return PidBinding::Ambiguous;
        }
    }
    found
        .map(|s| PidBinding::Unique(s.into()))
        .unwrap_or_default()
}

fn is_claude(exe: &str) -> bool {
    exe.ends_with("/claude") || exe.contains("/.local/share/claude/versions/")
}
#[cfg(target_os = "macos")]
fn mac_start(pid: u32) -> Option<u64> {
    let mut data = std::mem::MaybeUninit::<libc::proc_bsdinfo>::uninit();
    let size = std::mem::size_of::<libc::proc_bsdinfo>() as i32;
    // Require a complete BSD record before using the kernel process birth time.
    unsafe {
        if libc::proc_pidinfo(
            pid as i32,
            libc::PROC_PIDTBSDINFO,
            0,
            data.as_mut_ptr().cast(),
            size,
        ) != size
        {
            return None;
        }
        let info = data.assume_init();
        (info.pbi_pid == pid).then_some(info.pbi_start_tvsec * 1000 + info.pbi_start_tvusec / 1000)
    }
}
#[cfg(all(test, not(target_os = "macos")))]
fn mac_start(_: u32) -> Option<u64> {
    None
}
#[cfg(any(test, target_os = "linux"))]
pub(super) fn linux_start(root: &std::path::Path, fields: &[&str]) -> Option<u64> {
    let boot = fs::read_to_string(root.join("stat"))
        .ok()?
        .lines()
        .find_map(|l| l.strip_prefix("btime ")?.parse::<u64>().ok())?;
    let ticks = fields.get(19)?.parse::<u64>().ok()?;
    let hz = unsafe { libc::sysconf(libc::_SC_CLK_TCK) };
    if hz <= 0 {
        return None;
    }
    boot.checked_mul(1000)?
        .checked_add(ticks.checked_mul(1000)? / hz as u64)
}
pub(super) fn claude_session(
    home: &std::path::Path,
    pid: u32,
    cwd: Option<&str>,
    birth: Option<u64>,
) -> PidBinding {
    use std::io::Read;
    use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
    let file = home.join(".claude/sessions").join(format!("{pid}.json"));
    let read = || -> Option<String> {
        let f = std::fs::OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
            .open(file)
            .ok()?;
        let meta = f.metadata().ok()?;
        if !meta.is_file()
            || meta.uid() != unsafe { libc::geteuid() }
            || meta.mode() & 0o022 != 0
            || meta.len() > 65536
        {
            return None;
        }
        let mut buf = Vec::new();
        f.take(65537).read_to_end(&mut buf).ok()?;
        let row: serde_json::Value = serde_json::from_slice(&buf).ok()?;
        let id = row["sessionId"].as_str()?;
        let start = birth?;
        let stamped = row["startedAt"].as_u64()?;
        if row["pid"].as_u64()? != pid as u64
            || row["cwd"].as_str()? != cwd?
            || !uuid(id)
            || stamped < start
            || stamped - start > 120000
            || meta.mtime() < (start / 1000) as i64
        {
            return None;
        }
        Some(id.into())
    };
    read().map(PidBinding::Unique).unwrap_or_default()
}
