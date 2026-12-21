use super::*;
#[test]
fn session_state_safety_guards() {
    for s in [
        SessionState::Idle,
        SessionState::Busy,
        SessionState::AwaitingApproval,
        SessionState::Unknown,
    ] {
        assert_eq!(s.is_safe_to_restart(), s == SessionState::Idle);
        assert_eq!(s.is_waitable(), s == SessionState::Busy)
    }
}
#[test]
fn report_counts_and_json_contract() {
    let mut r = RefreshReport {
        schema_version: 1,
        mode: RunMode::Status,
        target_tools: vec![ToolKind::Codex],
        tools: vec![],
        instances: vec![],
        summary: ReportCounts::default(),
        warnings: vec![],
    };
    for action in [
        InstanceAction::RestartedVerified,
        InstanceAction::RecoveredToPreviousVersion,
        InstanceAction::Skipped(SkipReason::Caller),
        InstanceAction::Skipped(SkipReason::Exited),
        InstanceAction::FailedExitTimeout,
        InstanceAction::FailedVerification,
    ] {
        r.instances.push(InstanceOutcome {
            location: None,
            id_source: None,
            host: HostKind::Tmux,
            target_id: "%1".into(),
            tool: ToolKind::Codex,
            pid: 1,
            state: SessionState::Unknown,
            action,
            version_before: None,
            version_after: None,
            new_pid: None,
            diagnostic: None,
            manual_recovery_command: None,
        })
    }
    r.recompute_counts();
    assert_eq!(
        (
            r.summary.total,
            r.summary.restarted,
            r.summary.recovered,
            r.summary.skipped,
            r.summary.failed
        ),
        (6, 1, 1, 2, 2)
    );
    let j = serde_json::to_value(r).unwrap();
    assert_eq!(j["schema_version"], 1);
    assert_eq!(j["mode"], "status")
}
#[test]
fn tool_names_round_trip() {
    for t in ToolKind::all() {
        assert_eq!(t.name().parse(), Ok(t));
    }
    assert!("other".parse::<ToolKind>().is_err());
}
