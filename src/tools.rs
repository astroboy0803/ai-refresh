use std::{
    fs::{self, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};
pub struct FileLock(std::fs::File);
impl FileLock {
    pub fn try_acquire(path: &Path) -> io::Result<Self> {
        if let Some(p) = path.parent() {
            fs::create_dir_all(p)?
        }
        let mut o = OpenOptions::new();
        o.create(true).read(true).write(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            o.mode(0o600);
        }
        let f = o.open(path)?;
        #[cfg(unix)]
        {
            use std::os::fd::AsRawFd;
            if unsafe { libc::flock(f.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } != 0 {
                return Err(io::Error::last_os_error());
            }
        }
        Ok(Self(f))
    }
}
impl Drop for FileLock {
    fn drop(&mut self) {
        #[cfg(unix)]
        {
            use std::os::fd::AsRawFd;
            unsafe {
                libc::flock(self.0.as_raw_fd(), libc::LOCK_UN);
            }
        }
    }
}
pub fn write_atomic_0600(path: &Path, content: &[u8]) -> io::Result<()> {
    if let Some(p) = path.parent() {
        fs::create_dir_all(p)?
    }
    let mut tmp = PathBuf::from(path);
    let n = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    tmp.set_extension(format!("tmp-{}-{n}", std::process::id()));
    let result = (|| {
        let mut o = OpenOptions::new();
        o.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            o.mode(0o600);
        }
        let mut f = o.open(&tmp)?;
        f.write_all(content)?;
        f.sync_all()?;
        fs::rename(&tmp, path)?;
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(tmp);
    }
    result
}

thread_local! {
    static DEADLINE:std::cell::Cell<Option<std::time::Instant>>=const {std::cell::Cell::new(None)};
}
pub(crate) fn set_deadline(end: std::time::Instant) {
    DEADLINE.set(Some(end))
}
pub(crate) fn read_output(cmd: &mut std::process::Command) -> io::Result<std::process::Output> {
    use std::{
        io::Read,
        process::Stdio,
        thread,
        time::{Duration, Instant},
    };
    let Some(end) = DEADLINE.get() else {
        return cmd.output();
    };
    if Instant::now() >= end {
        return Err(io::ErrorKind::TimedOut.into());
    }
    let mut child = cmd
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .stdout(Stdio::piped())
        .spawn()?;
    let mut pipe = child.stdout.take().unwrap();
    let reader = thread::spawn(move || {
        let mut data = vec![];
        pipe.read_to_end(&mut data).map(|_| data)
    });
    loop {
        if let Some(status) = child.try_wait()? {
            return Ok(std::process::Output {
                status,
                stdout: reader
                    .join()
                    .map_err(|_| io::Error::other("read failed"))??,
                stderr: vec![],
            });
        }
        let left = end.saturating_duration_since(Instant::now());
        if left.is_zero() {
            let _ = child.kill();
            let _ = child.wait();
            return Err(io::ErrorKind::TimedOut.into());
        }
        thread::sleep(left.min(Duration::from_millis(5)));
    }
}
