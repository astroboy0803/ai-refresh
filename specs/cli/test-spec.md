# CLI 測試規格

## 驗收原則

- 遵循 [SDD 規範](../../standards/sdd/standard.md#開發與測試) 與 [專案測試要求](../../standards/project/testing.md)。
- 全部預設測試 100% 離線，透過 `run_with_args` 注入假引擎與記憶體緩衝區驗證 `stdout`、`stderr` 與結束碼。
- 入口轉接核對：`src/main.rs` 僅將 OS 參數轉接至 `ai_refresh::cli::run`（由 `src/lib.rs` 匯出並委託 `src/cli.rs`）；整合測試 `tests/coverage.rs::invalid_cli_stops_before_discovery` 亦覆蓋實際執行檔入口。

## 測試範圍：參數驗證、輸出格式與穩定語意結束碼

### CLI-T01：互斥旗標與越界參數回傳結束碼 2

對應規格：[specs/cli/spec.md](spec.md) `CLI-01`、`CLI-03`

測試目標：

驗證 `--status --dry-run`、`--status --wait`、`--dry-run --wait`、單獨 `--wait-timeout 60`、`--wait --wait-timeout 0` 與未知工具名一律拒絕執行並回傳結束碼 `2`。

#### Given

- 六組非法命令列參數陣列與假引擎（計數器初始為 `0`）。

#### When

- 呼叫 `run_with_args`。

#### Then

- 全數回傳結束碼 `2`，`stderr` 包含明確錯誤訊息，且假引擎呼叫次數為 `0`。

### CLI-T02：`--format json` 輸出單一合法 JSON 且不混雜診斷文字

對應規格：[specs/cli/spec.md](spec.md) `CLI-02`

測試目標：

確認 JSON 模式輸出符合 `RefreshReport` 契約且可被 `serde_json::from_str` 直接解析。

#### Given

- 假引擎回傳含一筆已重啟與一筆略過實例的 `RefreshReport`。

#### When

- 以 `["ai-refresh", "codex", "--status", "--format", "json"]` 呼叫 `run_with_args`。

#### Then

- 結束碼為 `0`，`stdout` 為合法 JSON，包含 `schema_version: 1`、`mode: "status"` 與兩筆 `instances`。

### CLI-T03：穩定語意結束碼優先順序（15 > 12 > 11 > 1 > 10 > 0）

對應規格：[specs/cli/spec.md](spec.md) `CLI-03`

測試目標：

驗證不同引擎錯誤與報告組合對應正確的語意結束碼，且較嚴重錯誤優先覆蓋部分略過。

#### Given

- 六組假引擎回傳：`LockBusy`、同時有 `FailedVerification` 與 `Skipped`、`ToolUpdateFailed`、`HostFatal`、僅有新版但 `Skipped(NotIdle)`、全部 `RestartedVerified`。

#### When

- 呼叫 `run_with_args`。

#### Then

- 結束碼依序為 `15`、`12`、`11`、`1`、`10`、`0`。

### CLI-T04：`text` 模式於失敗時印出明確手動復原指令

對應規格：[specs/cli/spec.md](spec.md) `CLI-02`

測試目標：

確認純文字報告在實例驗證失敗時，將 `manual_recovery_command` 清楚顯示給使用者。

#### Given

- 假引擎回傳含 `FailedVerification` 與 `manual_recovery_command` 的報告。

#### When

- 以 `["ai-refresh", "claude"]` 呼叫 `run_with_args`。

#### Then

- 結束碼為 `12`，`stdout` 包含該手動復原指令與失敗原因。

### CLI-T05：`--help`/`-h` 與 `--version`/`-V` 寫入 `stdout` 並回傳結束碼 0

對應規格：[specs/cli/spec.md](spec.md) `CLI-01`

測試目標：

驗證說明與版本查詢皆輸出至 `stdout`、`stderr` 為空、結束碼為 `0`，且不觸發任何宿主探索。

#### Given

- 清空 `PATH` 的執行環境。

#### When

- 分別以 `--help`、`-h`、`--version`、`-V` 執行 `ai-refresh`。

#### Then

- 皆以結束碼 `0` 退出，輸出位於 `stdout`，`stderr` 為空。

## 測試實作

### 案例追溯

| 案例 ID | 測試檔案與名稱 | 測試類型 | 執行類別 | 前置資料與失敗控制 | 實際呼叫 | 結果與副作用檢查 | 測試後清理 |
|---|---|---|---|---|---|---|---|
| CLI-T01 | `tests/coverage.rs`／`invalid_cli_stops_before_discovery`、`src/engine/test.rs`／`engine::test::text_and_errors`、`detached_caller_requires_valid_protection` | 整合／單元 | 預設 | 衝突旗標、未知工具名、非法 `--protect-pane`（如 `bad`、`%`）與越界參數 | `Command::new(CARGO_BIN_EXE_ai-refresh)`、`cli::run_with_args` | 斷言結束碼 `2`、錯誤寫入 `stderr`、`stdout` 為空且不觸發探索 | 無 |
| CLI-T02 | `src/engine/test.rs`／`engine::test::offline_cli_transactions` | 單元 | 預設 | 隔離鎖與 `Mock` 引擎（`--status`/`--dry-run` JSON） | `cli::run_with_args(["ai-refresh","codex","--format","json", ...])` | 解析 `stdout` JSON 並斷言結束碼 `0` 與零寫入 | 自動清理 `TempDir` |
| CLI-T03 | `src/engine/test.rs`／`engine::test::offline_cli_transactions`、`text_and_errors`、`lock_before_discovery` | 單元 | 預設 | 多組交易情境與錯誤（`0`/`1`/`2`/`10`/`11`/`12`/`15`） | `cli::run_with_args(...)` | 斷言全部穩定語意結束碼與優先順序正確 | 自動清理 `TempDir` |
| CLI-T04 | `src/engine/test.rs`／`engine::test::text_and_errors` | 單元 | 預設 | 驗證失敗報告（`--format text`） | `cli::run_with_args(...)` | 斷言結束碼 `12` 且 `stdout` 含診斷與 `recovery:` 手動復原指令 | 自動清理 `TempDir` |
| CLI-T05 | `tests/coverage.rs`／`help_uses_stdout`、`version_uses_stdout` | 整合 | 預設 | 清空 `PATH` 執行 `--help`/`-h` 與 `--version`/`-V` | `Command::new(CARGO_BIN_EXE_ai-refresh)` | 斷言結束碼 `0`、輸出至 `stdout` 且 `stderr` 為空 | 無 |
