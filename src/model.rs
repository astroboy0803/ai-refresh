use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ToolKind {
    Codex,
    Claude,
    Agy,
}
impl ToolKind {
    pub fn all() -> [Self; 3] {
        [Self::Codex, Self::Claude, Self::Agy]
    }
    pub fn name(self) -> &'static str {
        match self {
            Self::Codex => "codex",
            Self::Claude => "claude",
            Self::Agy => "agy",
        }
    }
}
impl std::str::FromStr for ToolKind {
    type Err = ();
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "codex" => Ok(Self::Codex),
            "claude" => Ok(Self::Claude),
            "agy" => Ok(Self::Agy),
            _ => Err(()),
        }
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HostKind {
    Tmux,
    Iterm2,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RunMode {
    Status,
    DryRun,
    Refresh,
    RefreshWait,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SessionState {
    Idle,
    Busy,
    AwaitingApproval,
    Unknown,
}
impl SessionState {
    pub fn is_safe_to_restart(self) -> bool {
        self == Self::Idle
    }
    pub fn is_waitable(self) -> bool {
        self == Self::Busy
    }
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SkipReason {
    Caller,
    UpToDate,
    NotIdle(SessionState),
    WaitTimeout,
    MissingConversationId,
    MissingCwd,
    ToolUpdateFailed,
    Exited,
    Unsupported,
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "action", content = "reason")]
pub enum InstanceAction {
    Inspected,
    WouldRestart,
    RestartedVerified,
    RecoveredToPreviousVersion,
    Skipped(SkipReason),
    FailedExitTimeout,
    FailedVerification,
}
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum PidBinding {
    #[default]
    Missing,
    Unique(String),
    Ambiguous,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DiscoveredInstance {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub location: Option<String>,
    #[serde(skip)]
    pub binding: PidBinding,
    pub tty: String,
    pub loaded_version: Option<String>,
    pub has_children: bool,
    pub exe_deleted: bool,
    pub host: HostKind,
    pub target_id: String,
    pub tool: ToolKind,
    pub pid: u32,
    pub cwd: Option<String>,
    pub exe_path: Option<String>,
    pub argv: Vec<String>,
    pub screen: String,
    pub caller: bool,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ToolVersionSummary {
    pub tool: ToolKind,
    pub before: Option<String>,
    pub after: Option<String>,
    pub binary_path: Option<String>,
    pub update_succeeded: Option<bool>,
    pub error: Option<String>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct InstanceOutcome {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub location: Option<String>,
    #[serde(default)]
    pub id_source: Option<String>,
    pub host: HostKind,
    pub target_id: String,
    pub tool: ToolKind,
    pub pid: u32,
    pub state: SessionState,
    pub action: InstanceAction,
    pub version_before: Option<String>,
    pub version_after: Option<String>,
    pub new_pid: Option<u32>,
    pub diagnostic: Option<String>,
    pub manual_recovery_command: Option<String>,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct ReportCounts {
    pub total: usize,
    pub restarted: usize,
    pub skipped: usize,
    pub failed: usize,
    pub recovered: usize,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RefreshReport {
    pub schema_version: u32,
    pub mode: RunMode,
    pub target_tools: Vec<ToolKind>,
    pub tools: Vec<ToolVersionSummary>,
    pub instances: Vec<InstanceOutcome>,
    pub summary: ReportCounts,
    pub warnings: Vec<String>,
}
impl RefreshReport {
    pub fn recompute_counts(&mut self) {
        self.summary = ReportCounts::default();
        self.summary.total = self.instances.len();
        for i in &self.instances {
            match i.action {
                InstanceAction::RestartedVerified => self.summary.restarted += 1,
                InstanceAction::RecoveredToPreviousVersion => self.summary.recovered += 1,
                InstanceAction::Skipped(_) => self.summary.skipped += 1,
                InstanceAction::FailedExitTimeout | InstanceAction::FailedVerification => {
                    self.summary.failed += 1
                }
                _ => {}
            }
        }
    }
}
pub struct RefreshRequest {
    pub reload: bool,
    pub status_timeout: Option<u64>,
    pub mode: RunMode,
    pub target_tools: Vec<ToolKind>,
    pub wait_timeout: u64,
    pub protect_pane: Option<String>,
}
#[cfg(test)]
mod test;
