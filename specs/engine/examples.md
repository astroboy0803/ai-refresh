# Engine 使用範例

## 使用原則

- 範例以可注入假物件示範離線呼叫 `RefreshEngine::execute`，不觸碰真實終端機。

## 執行唯讀盤點

### 注入假宿主執行 `--status` 盤點

說明：

展示 `cli` 或測試如何建構 `RefreshRequest` 並呼叫引擎取得 `RefreshReport`。

規格依據：

- `ENG-01`、`ENG-02`

前置條件：

- 已準備實作 `TerminalHost`、`ProcessInspector`、`ToolAdapter`、`Clock` 之相依物件。

操作方式：

```rust
use ai_refresh::engine::RefreshRequest;
use ai_refresh::model::{RunMode, ToolKind};
use std::time::Duration;

let request = RefreshRequest {
    mode: RunMode::Status,
    target_tools: vec![ToolKind::Codex, ToolKind::Claude, ToolKind::Agy],
    wait_timeout: Duration::from_secs(300),
};
```

預期結果：

- 引擎僅執行唯讀盤點並回傳含 `tools`、`instances`、`summary`、`warnings` 的 `RefreshReport`。
