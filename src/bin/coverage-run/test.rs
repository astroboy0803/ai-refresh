use super::*;
#[test]
fn builds_locked_offline_coverage_plan() {
    let tmp = tempfile::tempdir().unwrap();
    let mut config: Config = toml::from_str(include_str!("../../../config/coverage.toml")).unwrap();
    config.report = tmp.path().join("report.json");
    measure(&config,tmp.path(),Path::new("llvm"),|cmd|{
 let args:Vec<_>=cmd.get_args().map(|s|s.to_string_lossy().into_owned()).collect();
 match cmd.get_program().to_str().unwrap(){
 "cargo"=>{assert_eq!(args,["test","--locked","--offline","--message-format=json"]);
 assert!(cmd.get_envs().any(|(k,v)|k=="RUSTFLAGS"&&v==Some("-C instrument-coverage".as_ref())));
 fs::write(tmp.path().join("new.profraw"),"")?;
 Ok(br#"{"reason":"compiler-artifact","profile":{"test":true},"executable":"test-bin"}"#.to_vec())},
 "llvm/llvm-profdata"=>{assert!(args.last().unwrap().ends_with("new.profraw"));Ok(vec![])},
 "llvm/llvm-cov"=>{assert!(args.ends_with(&["-object".into(),"test-bin".into()]));Ok(b"{}".to_vec())},
 _=>panic!()
 }
 }).unwrap();
    assert_eq!(fs::read(config.report).unwrap(), b"{}");
}

#[test]
fn refuses_incomplete_artifacts() {
    let tmp = tempfile::tempdir().unwrap();
    let cfg: Config = toml::from_str(include_str!("../../../config/coverage.toml")).unwrap();
    for missing_profile in [true, false] {
        let error=measure(&cfg,tmp.path(),Path::new("llvm"),|cmd|{
 assert_eq!(cmd.get_program(),"cargo");
 if missing_profile{
 Ok(br#"{"reason":"compiler-artifact","profile":{"test":true},"executable":"test-bin"}"#.to_vec())
 }else{
 fs::write(tmp.path().join("profile.profraw"),"")?;
 Ok(b"test log".to_vec())
 }
 }).unwrap_err();
        assert_eq!(error.to_string(), "no profiles or executables");
    }
}
