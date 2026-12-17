use super::*;
#[test]
fn rejects_single_file_below_90_or_unloaded() {
    let cfg = Config {
        minimum_line_coverage: 90.0,
        report: String::new(),
        source: "src".into(),
    };
    let files = vec![
        "src/a.rs".to_owned(),
        "src/b.rs".to_owned(),
        "src/c.rs".to_owned(),
    ];
    let report = serde_json::json!({"data":[{"files":[{"filename":"src/a.rs","summary":{"lines":{"count":100,"covered":98}}},{"filename":"src/b.rs","summary":{"lines":{"count":100,"covered":89.9}}}]}]});
    let Err(bad) = evaluate_gate(&cfg, &files, &report) else {
        panic!("must fail")
    };
    assert_eq!(bad.len(), 2);
    assert!(bad.contains(&("src/b.rs".into(), 89.9)));
    assert!(bad.contains(&("src/c.rs".into(), 0.0)))
}
