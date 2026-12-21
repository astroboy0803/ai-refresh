use super::*;
use std::{fs, os::unix::fs::PermissionsExt, path::Path, process::Command};
fn invalid() -> io::Error {
    io::Error::other("unverified installation")
}
pub struct SystemUpdateExecutor {
    pub(super) path: std::ffi::OsString,
}
impl Default for SystemUpdateExecutor {
    fn default() -> Self {
        Self {
            path: std::env::var_os("PATH").unwrap_or_default(),
        }
    }
}
impl SystemUpdateExecutor {
    fn path_for(&self, t: ToolKind) -> io::Result<String> {
        std::env::split_paths(&self.path)
            .map(|dir| dir.join(t.name()))
            .find(|p| p.is_absolute() && p.to_str().is_some_and(|s| self.executable(s)))
            .and_then(|p| p.into_os_string().into_string().ok())
            .ok_or_else(invalid)
    }
}
pub(super) fn plan(t: ToolKind, stable: &str, real: &str) -> io::Result<(String, Vec<String>)> {
    if let Some((prefix, tail)) = real.split_once("/Caskroom/") {
        let mut parts = tail.split('/');
        let name = parts.next().ok_or_else(invalid)?;
        if !matches!(
            prefix,
            "/opt/homebrew" | "/usr/local" | "/home/linuxbrew/.linuxbrew"
        ) || !parts.next().is_some_and(|v| !v.is_empty())
            || parts.next().is_none()
        {
            return Err(invalid());
        }
        match (t, name) {
            (ToolKind::Codex, "codex")
            | (ToolKind::Claude, "claude-code" | "claude-code@latest") => {
                return Ok((
                    format!("{prefix}/bin/brew"),
                    vec!["upgrade".into(), "--cask".into(), name.into()],
                ))
            }
            (ToolKind::Agy, "agy" | "antigravity-cli") => (),
            _ => return Err(invalid()),
        }
    } else if ["/Cellar/", "/node_modules/", "/snap/", "/nix/store/"]
        .iter()
        .any(|s| real.contains(s))
    {
        return Err(invalid());
    }
    Ok((stable.into(), vec!["update".into()]))
}
fn probe(bin: &str) -> io::Result<String> {
    let o = crate::tools::read_output(Command::new(bin).arg("--version"))?;
    if !o.status.success() {
        return Err(invalid());
    }
    let output = std::str::from_utf8(&o.stdout).map_err(|_| invalid())?;
    let mut versions = output
        .split_whitespace()
        .filter(|s| s.split('.').count() == 3 && s.split('.').all(|n| n.parse::<u32>().is_ok()));
    let v = versions.next().ok_or_else(invalid)?;
    if versions.next().is_some() {
        return Err(invalid());
    }
    Ok(v.into())
}

impl UpdateExecutor for SystemUpdateExecutor {
    fn installed(&self, t: ToolKind) -> io::Result<Image> {
        let stable = self.path_for(t)?;
        let real = fs::canonicalize(&stable)?;
        let version = probe(&stable)?;
        if fs::canonicalize(&stable)? != real {
            return Err(invalid());
        }
        Ok((
            version,
            real.into_os_string().into_string().map_err(|_| invalid())?,
        ))
    }
    fn stable(&self, t: ToolKind, _: &str) -> io::Result<String> {
        self.path_for(t)
    }
    fn update(&self, t: ToolKind) -> io::Result<()> {
        let stable = self.path_for(t)?;
        let real = fs::canonicalize(&stable)?;
        let (program, args) = plan(t, &stable, real.to_str().ok_or_else(invalid)?)?;
        if !Command::new(program).args(args).output()?.status.success() {
            return Err(io::Error::other("update failed"));
        }
        Ok(())
    }
    fn executable(&self, p: &str) -> bool {
        Path::new(p).is_absolute()
            && fs::metadata(p).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
    }
    fn previous(&self, path: &str, version: &str) -> bool {
        self.executable(path)
            && fs::canonicalize(path).is_ok_and(|p| p == Path::new(path))
            && probe(path).as_deref().ok() == Some(version)
    }
}
