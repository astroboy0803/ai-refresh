use serde::Deserialize;
use std::{
    fs, io,
    path::{Path, PathBuf},
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};

#[derive(Deserialize)]
struct Config {
    report: PathBuf,
    test_args: Vec<String>,
}
fn checked(cmd: &mut Command) -> io::Result<Vec<u8>> {
    let out = cmd.output()?;
    if !out.status.success() {
        eprintln!("{}", String::from_utf8_lossy(&out.stderr));
        return Err(io::Error::other(format!("{:?} failed", cmd.get_program())));
    }
    Ok(out.stdout)
}
fn tools() -> io::Result<PathBuf> {
    let sysroot = String::from_utf8_lossy(&checked(
        Command::new("rustc").args(["--print", "sysroot"]),
    )?)
    .trim()
    .to_owned();
    let info = checked(Command::new("rustc").arg("-vV"))?;
    let info = String::from_utf8_lossy(&info);
    let field = |key: &str| {
        info.lines()
            .find_map(|l| l.strip_prefix(key))
            .ok_or_else(|| io::Error::other("rustc metadata"))
    };
    let host = field("host: ")?;
    let version = field("LLVM version: ")?;
    for dir in [
        Path::new(&sysroot)
            .join("lib/rustlib")
            .join(host)
            .join("bin"),
        "/opt/homebrew/opt/llvm/bin".into(),
        "/usr/local/opt/llvm/bin".into(),
        "/usr/bin".into(),
    ] {
        if ["llvm-profdata", "llvm-cov"].iter().all(|name| {
            Command::new(dir.join(name))
                .arg("--version")
                .output()
                .is_ok_and(|o| {
                    o.status.success()
                        && String::from_utf8_lossy(&o.stdout)
                            .split_whitespace()
                            .any(|v| {
                                v == version
                                    || v.split_once("-rust-").is_some_and(|(n, _)| n == version)
                            })
                })
        }) {
            return Ok(dir);
        }
    }
    Err(io::Error::other(format!(
        "missing LLVM {version} coverage tools"
    )))
}
fn measure(
    config: &Config,
    dir: &Path,
    llvm: &Path,
    run: impl Fn(&mut Command) -> io::Result<Vec<u8>>,
) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    let log = run(Command::new("cargo")
        .args(&config.test_args)
        .env_remove("CARGO_ENCODED_RUSTFLAGS")
        .env("CARGO_TARGET_DIR", "target/instrumented")
        .env("RUSTFLAGS", "-C instrument-coverage")
        .env("LLVM_PROFILE_FILE", dir.join("%m-%p.profraw")))?;
    let mut objects = std::collections::BTreeSet::new();
    for line in log.split(|b| *b == b'\n') {
        let Ok(msg) = serde_json::from_slice::<serde_json::Value>(line) else {
            continue;
        };
        if msg["reason"] == "compiler-artifact"
            && (msg["profile"]["test"] == true || msg["target"]["kind"][0] == "bin")
        {
            if let Some(path) = msg["executable"].as_str() {
                objects.insert(path.to_owned());
            }
        }
    }
    let profiles: Vec<_> = fs::read_dir(dir)?
        .collect::<io::Result<Vec<_>>>()?
        .into_iter()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "profraw"))
        .collect();
    if profiles.is_empty() || objects.is_empty() {
        return Err(io::Error::other("no profiles or executables"));
    }
    let merged = dir.join("merged.profdata");
    run(Command::new(llvm.join("llvm-profdata"))
        .args(["merge", "-sparse", "-o"])
        .arg(&merged)
        .args(profiles))?;
    let mut export = Command::new(llvm.join("llvm-cov"));
    export.args(["export", "-instr-profile"]).arg(merged);
    for path in objects {
        export.arg("-object").arg(path);
    }
    let report = run(&mut export)?;
    ai_refresh::tools::write_atomic_0600(&config.report, &report)
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let cfg: Config = toml::from_str(&fs::read_to_string("config/coverage.toml")?)?;
    if cfg.report.is_file() {
        fs::remove_file(&cfg.report)?
    }
    let dir = std::env::current_dir()?.join(format!(
        "target/profiles-{}-{}",
        std::process::id(),
        SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos()
    ));
    let llvm = tools()?;
    measure(&cfg, &dir, &llvm, checked)?;
    fs::remove_dir_all(dir)?;
    Ok(())
}
#[cfg(test)]
#[path = "coverage-run/test.rs"]
mod test;
