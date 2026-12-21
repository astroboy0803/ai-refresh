use super::*;
use crate::host::Round;
use std::{
    collections::BTreeMap,
    sync::{mpsc, Arc, Mutex},
};

type Host = Arc<dyn TerminalHost>;
type Key = (HostKind, u32);
#[derive(Default)]
pub(super) struct Scan {
    pub rows: Vec<DiscoveredInstance>,
    pub versions: BTreeMap<ToolKind, Option<Image>>,
    pub paths: BTreeMap<ToolKind, String>,
    pub states: BTreeMap<Key, SessionState>,
    pub warnings: Vec<String>,
}
enum ResultPart {
    Terminals(Host, io::Result<Vec<DiscoveredInstance>>),
    Version(ToolKind, Option<Image>, Option<String>),
    Screen(Key, Option<SessionState>),
}
type Job = Box<dyn FnOnce() -> ResultPart + Send>;

pub(super) fn collect(
    hosts: &[Host],
    updater: &Arc<dyn UpdateExecutor>,
    target: &[ToolKind],
    request: &RefreshRequest,
    start: Instant,
) -> Scan {
    let mut scan = Scan::default();
    let round = Arc::new(Round::default());
    if request.mode != RunMode::Status {
        for host in hosts {
            match host.scan(&round) {
                Ok(rows) => scan.rows.extend(rows),
                Err(e) => scan.warnings.push(sanitize(&e.to_string())),
            }
        }
        return scan;
    }
    let deadline = start + Duration::from_secs(request.status_timeout.unwrap_or(30).min(3600));
    let (jobs, rx) = mpsc::channel::<Job>();
    let rx = Arc::new(Mutex::new(rx));
    let (tx, results) = mpsc::channel();
    // Only read-only jobs are admitted. A hung adapter must not delay the caller past its budget.
    for _ in 0..6 {
        let rx = rx.clone();
        let tx = tx.clone();
        thread::spawn(move || {
            // Leave time to reap a blocked command before returning partial results.
            let stop = deadline - Duration::from_millis(20);
            crate::tools::set_deadline(stop);
            loop {
                let job = rx.lock().unwrap().recv();
                let Ok(job) = job else { break };
                if Instant::now() >= stop {
                    break;
                }
                let part = job();
                if Instant::now() >= stop || tx.send(part).is_err() {
                    break;
                }
            }
        });
    }
    drop(tx);
    let mut pending = hosts.len() + target.len();
    for h in hosts {
        let host = h.clone();
        let round = round.clone();
        let _ = jobs.send(Box::new(move || {
            ResultPart::Terminals(host.clone(), host.scan(&round))
        }));
    }
    for &tool in target {
        let updater = updater.clone();
        let _ = jobs.send(Box::new(move || {
            let image = updater.installed(tool).ok();
            let path = image.as_ref().and_then(|i| updater.stable(tool, &i.1).ok());
            ResultPart::Version(tool, image, path)
        }));
    }
    while pending > 0 {
        let Ok(part) = results.recv_timeout(deadline.saturating_duration_since(Instant::now()))
        else {
            break;
        };
        pending -= 1;
        match part {
            ResultPart::Terminals(_, Err(e)) => scan.warnings.push(sanitize(&e.to_string())),
            ResultPart::Terminals(host, Ok(rows)) => {
                crate::cli::phase("辨識終端機狀態");
                for d in rows {
                    if d.exe_path.is_some()
                        && !d.caller
                        && request.protect_pane.as_ref() != Some(&d.target_id)
                        && target.contains(&d.tool)
                    {
                        let host = host.clone();
                        let id = d.target_id.clone();
                        let key = (d.host, d.pid);
                        pending += 1;
                        let _ = jobs.send(Box::new(move || {
                            let state = host
                                .capture(&id)
                                .ok()
                                .map(|text| adapter(d.tool).classify(&text, d.has_children));
                            ResultPart::Screen(key, state)
                        }));
                    }
                    scan.rows.push(d);
                }
            }
            ResultPart::Version(t, v, p) => {
                scan.versions.insert(t, v);
                if let Some(p) = p {
                    scan.paths.insert(t, p);
                }
            }
            ResultPart::Screen(key, Some(state)) => {
                scan.states.insert(key, state);
            }
            ResultPart::Screen(_, None) => scan.warnings.push("無法擷取終端畫面".into()),
        }
    }
    if pending != 0 || Instant::now() >= deadline {
        scan.warnings.push(format!(
            "盤點逾時，保留部分結果，略過 {pending} 項未完成查詢"
        ));
    }
    scan
}
