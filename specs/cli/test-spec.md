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

### CLI-T06：互動文字模式 `stderr` 階段進度、每秒刷新、退出清除與 JSON／`--quiet` 不污染

對應規格：[specs/cli/spec.md](spec.md) `CLI-02`

測試目標：

驗證互動文字模式（`--format text`、`stderr` 為 TTY、未啟用 `--quiet`）立即於 `stderr` 顯示目前階段與經過秒數、阻塞期間每秒刷新並於退出前清除；而在 `--format json`、`--quiet` 或非 TTY `stderr` 下完全不輸出進度列。

#### Given

- 注入可控時間與阻塞點的假引擎，分別模擬：(1) 互動 TTY `stderr` + `--format text`；(2) `--format text --quiet`；(3) `--format json`；(4) 非 TTY `stderr`。

#### When

- 呼叫 CLI 入口執行盤點並推進模擬時間超過 2 秒。

#### Then

- 情境 1：`stderr` 立即出現階段名稱與經過秒數、阻塞期間每秒刷新，結束前送出清除序列；`stdout` 僅含乾淨繁中表格。
- 情境 2、3、4：`stderr` 無任何進度列；情境 3 的 `stdout` 可直接以 `serde_json::from_str` 解析且既有 `schema_version: 1` 欄位完整無缺。

### CLI-T07：預設繁中表格（含 `session:window.pane`、實際／安裝版本、狀態、摘要耗時）與 `--verbose`/`--quiet`

對應規格：[specs/cli/spec.md](spec.md) `CLI-02`

測試目標：

驗證預設 `--format text` 以台灣繁體中文表格顯示 `tmux session:window.pane`、實際執行版本、磁碟安裝版本、中文安全狀態、處置摘要與總耗時；`--verbose` 顯示額外診斷資訊，`--quiet` 只顯示最終精簡結果。

#### Given

- 假引擎回傳含 `tmux`（具 `session:window.pane`，如 `work:1.0`）與 `iTerm2` 實例、實際／安裝版本、警告與診斷資訊的 `RefreshReport`。

#### When

- 分別以預設、`--verbose`、`--quiet` 執行 `--format text`。

#### Then

- 預設輸出包含繁中表頭、`work:1.0`、實際版本與安裝版本、狀態、計數摘要與耗時。
- `--verbose` 額外輸出診斷與警告明細；`--quiet` 僅輸出最終精簡結果且不輸出進度列。

### CLI-T08：v0.2.0 新增旗標組合驗證（`--reload`、`--dry-run --reload`、`--status --timeout`、`--verbose`/`--quiet` 互斥）

對應規格：[specs/cli/spec.md](spec.md) `CLI-01`、`CLI-03`

測試目標：

驗證合法組合（`--dry-run --reload`、`--reload --wait`、`--status --timeout 15`）正確解析並傳遞給引擎；非法或互斥組合（`--status --reload`、`--timeout 10` 未帶 `--status`、`--status --timeout 0`、`--verbose --quiet`）立即回傳結束碼 `2` 且零外部呼叫。

#### Given

- 合法與非法命令列參數組合及假引擎（計數器初始為 `0`）。

#### When

- 逐組呼叫 `run_with_args`。

#### Then

- 合法組合正確傳遞 `reload`、`status_timeout` 等欄位至 `RefreshRequest`。
- 所有非法或互斥組合皆回傳結束碼 `2`、錯誤寫入 `stderr`、`stdout` 為空且假引擎呼叫次數為 `0`。

## 測試實作

### 案例追溯

| 案例 ID | 測試檔案與名稱 | 測試類型 | 執行類別 | 前置資料與失敗控制 | 實際呼叫 | 結果與副作用檢查 | 測試後清理 |
|---|---|---|---|---|---|---|---|
| CLI-T01 | `tests/coverage.rs`／`invalid_cli_stops_before_discovery`、`src/engine/test.rs`／`engine::test::text_and_errors`、`detached_caller_requires_valid_protection` | 整合／單元 | 預設 | 衝突旗標、未知工具名、非法 `--protect-pane`（如 `bad`、`%`）與越界參數 | `Command::new(CARGO_BIN_EXE_ai-refresh)`、`cli::run_with_args` | 斷言結束碼 `2`、錯誤寫入 `stderr`、`stdout` 為空且不觸發探索 | 無 |
| CLI-T02 | `src/engine/test.rs`／`engine::test::offline_cli_transactions` | 單元 | 預設 | 隔離鎖與 `Mock` 引擎（`--status`/`--dry-run` JSON） | `cli::run_with_args(["ai-refresh","codex","--format","json", ...])` | 解析 `stdout` JSON 並斷言結束碼 `0` 與零寫入 | 自動清理 `TempDir` |
| CLI-T03 | `src/engine/test.rs`／`engine::test::offline_cli_transactions`、`text_and_errors`、`lock_before_discovery` | 單元 | 預設 | 多組交易情境與錯誤（`0`/`1`/`2`/`10`/`11`/`12`/`15`） | `cli::run_with_args(...)` | 斷言全部穩定語意結束碼與優先順序正確 | 自動清理 `TempDir` |
| CLI-T04 | `src/engine/test.rs`／`engine::test::text_and_errors` | 單元 | 預設 | 驗證失敗報告（`--format text`） | `cli::run_with_args(...)` | 斷言結束碼 `12` 且 `stdout` 含診斷與 `recovery:` 手動復原指令 | 自動清理 `TempDir` |
| CLI-T05 | `tests/coverage.rs`／`help_uses_stdout`、`version_uses_stdout` | 整合 | 預設 | 清空 `PATH` 執行 `--help`/`-h` 與 `--version`/`-V` | `Command::new(CARGO_BIN_EXE_ai-refresh)` | 斷言結束碼 `0`、輸出至 `stdout` 且 `stderr` 為空 | 無 |
| CLI-T06 | `src/cli/test.rs`／`cli::test::interactive_modes`、`small_tty`、`isolated_pty_dimensions` | 單元／整合 | 預設 | 隔離 PTY、可控終端寬度與互動／非互動模式 | `cli::run_with`、`cli::run_with_args` | 斷言互動 `stderr` 立即顯示階段與秒數、每秒刷新、窄窗不殘留並於退出清除，且 JSON／`--quiet`／非 TTY 零污染 | 無 |
| CLI-T07 | `src/cli/test.rs`／`cli::test::interactive_modes`、`narrow_rows_remain_one_line_per_instance` | 單元 | 預設 | 含 `session:window.pane`、實際／安裝版本、窄寬度與診斷之假 `RefreshReport` | `cli::run_with_args` | 斷言繁中表格每筆單列、摘要耗時、`--verbose` 診斷與 `--quiet` 精簡輸出 | 無 |
| CLI-T08 | `src/cli/test.rs`／`cli::test::interactive_modes`、`src/engine/test.rs`／`engine::test::reload_never_upgrades` | 單元／整合 | 預設 | `--reload`、`--dry-run --reload`、`--status --timeout` 與互斥組合 | `cli::run_with_args` | 斷言合法組合正確傳遞、衝突或越界回傳結束碼 `2` 且零引擎呼叫 | 無 |
