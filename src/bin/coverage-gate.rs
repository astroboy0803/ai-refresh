use serde::Deserialize;
use std::{collections::HashMap, fs, path::Path};
#[derive(Deserialize)]
struct Config {
    minimum_line_coverage: f64,
    report: String,
    source: String,
}
fn evaluate_gate(
    cfg: &Config,
    files: &[String],
    json: &serde_json::Value,
) -> Result<Vec<(String, f64)>, Vec<(String, f64)>> {
    let mut cov = HashMap::new();
    for data in json
        .get("data")
        .and_then(|x| x.as_array())
        .into_iter()
        .flatten()
        .filter_map(|x| x.get("files")?.as_array())
    {
        for f in data {
            if let (Some(name), Some(summary)) =
                (f.get("filename").and_then(|x| x.as_str()), f.get("summary"))
            {
                let l = summary.get("lines").unwrap_or(&serde_json::Value::Null);
                let count = l.get("count").and_then(|x| x.as_f64()).unwrap_or(0.0);
                let missed = l.get("covered").and_then(|x| x.as_f64()).unwrap_or(0.0);
                cov.insert(
                    Path::new(name)
                        .strip_prefix(std::env::current_dir().unwrap())
                        .unwrap_or(Path::new(name))
                        .to_path_buf(),
                    if count <= 0.0 || missed > count {
                        0.0
                    } else {
                        missed / count * 100.0
                    },
                );
            }
        }
    }
    let mut bad = vec![];
    let mut all = vec![];
    for f in files {
        let v = cov.get(Path::new(f)).copied().unwrap_or_default();
        println!("{v:6.2}% {f}");
        all.push((f.clone(), v));
        if v < cfg.minimum_line_coverage {
            bad.push((f.clone(), v));
        }
    }
    if bad.is_empty() && !all.is_empty() {
        Ok(all)
    } else {
        Err(bad)
    }
}
fn main() {
    let root = std::env::current_dir().unwrap();
    let result = (|| {
        let config: Config =
            toml::from_str(&fs::read_to_string(root.join("config/coverage.toml"))?)
                .map_err(std::io::Error::other)?;
        let report: serde_json::Value =
            serde_json::from_slice(&fs::read(root.join(&config.report))?)
                .map_err(std::io::Error::other)?;
        let mut files = vec![];
        collect(&root.join(&config.source), &root, &mut files)?;
        match evaluate_gate(&config, &files, &report) {
            Ok(_) => Ok(()),
            Err(_) => Err(std::io::Error::other("coverage below per-file threshold")),
        }
    })();
    if let Err(e) = result {
        eprintln!("{e}");
        std::process::exit(1)
    }
}
fn collect(dir: &Path, root: &Path, out: &mut Vec<String>) -> std::io::Result<()> {
    for e in fs::read_dir(dir)? {
        let p = e?.path();
        if p.is_dir() {
            collect(&p, root, out)?
        } else if p.extension().is_some_and(|x| x == "rs")
            && p.file_name().is_some_and(|x| x != "test.rs")
        {
            out.push(p.strip_prefix(root).unwrap().to_string_lossy().into_owned())
        }
    }
    Ok(())
}
#[cfg(test)]
#[path = "coverage-gate/test.rs"]
mod test;
