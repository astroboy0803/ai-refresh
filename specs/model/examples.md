# Model 使用範例

## 使用原則

- 範例使用合成資料與示意路徑（`/workspace/demo`、`%3`），不含真實對話或私人路徑。

## 建立與統計報告

### 建構安全狀態檢查與報告摘要

說明：

展示如何在模組中檢查 `SessionState` 並重算 `RefreshReport` 計數。

規格依據：

- `MOD-02`、`MOD-03`

前置條件：

- 已匯入 `ai_refresh::model::*`。

操作方式：

```rust
use ai_refresh::model::{RunMode, SessionState, ToolKind};

assert!(SessionState::Idle.is_safe_to_restart());
assert!(!SessionState::AwaitingApproval.is_safe_to_restart());
assert!(!SessionState::Unknown.is_waitable());
assert!(SessionState::Busy.is_waitable());
assert_eq!(ToolKind::all(), [ToolKind::Codex, ToolKind::Claude, ToolKind::Agy]);
let _mode = RunMode::Status;
```

預期結果：

- 僅 `Idle` 允許重啟、僅 `Busy` 允許等待，且工具預設順序固定為 `codex`、`claude`、`agy`。
