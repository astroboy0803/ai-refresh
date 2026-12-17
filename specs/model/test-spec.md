# Model 領域模型測試規格

## 驗收原則

- 遵循 [SDD 規範](../../standards/sdd/standard.md#開發與測試) 與 [專案測試要求](../../standards/project/testing.md)。
- 全數為 100% 離線單元測試，無外部 I/O。

## 測試範圍：狀態安全邊界與報告契約

### MOD-T01：只有 Idle 可重啟、只有 Busy 可等待

對應規格：[specs/model/spec.md](spec.md) `MOD-02`

測試目標：

確認 `SessionState` 的安全輔助方法嚴格落實 fail-closed 規則。

#### Given

- 四種 `SessionState`：`Idle`、`Busy`、`AwaitingApproval`、`Unknown`。

#### When

- 逐一呼叫 `is_safe_to_restart()` 與 `is_waitable()`。

#### Then

- 只有 `Idle.is_safe_to_restart()` 為 `true`，其餘三者皆為 `false`。
- 只有 `Busy.is_waitable()` 為 `true`，其餘三者皆為 `false`。

### MOD-T02：報告計數重算與 JSON 序列化穩定性

對應規格：[specs/model/spec.md](spec.md) `MOD-01`、`MOD-03`

測試目標：

確認 `RefreshReport::recompute_counts()` 精確分類所有處置結果，且 JSON 序列化使用固定 `snake_case` 與 `schema_version = 1`。

#### Given

- 包含 `RestartedVerified`、`RecoveredToPreviousVersion`、`Skipped(Caller)`、`Skipped(NotIdle)`、`FailedExitTimeout`、`FailedVerification` 六筆實例的 `RefreshReport`。

#### When

- 呼叫 `recompute_counts()` 並以 `serde_json::to_value` 序列化。

#### Then

- `total == 6`、`restarted == 1`、`recovered == 1`、`skipped == 2`、`failed == 2`。
- JSON 中 `schema_version == 1`，狀態與模式欄位皆為 `snake_case`。

## 測試實作

### 案例追溯

| 案例 ID | 測試檔案與名稱 | 測試類型 | 執行類別 | 前置資料與失敗控制 | 實際呼叫 | 結果與副作用檢查 | 測試後清理 |
|---|---|---|---|---|---|---|---|
| MOD-T01 | `src/model/test.rs`／`model::test::session_state_safety_guards` | 單元 | 預設 | 四種 `SessionState` 列舉值 | `state.is_safe_to_restart()`、`state.is_waitable()` | 斷言布林結果完全符合安全矩陣 | 無 |
| MOD-T02 | `src/model/test.rs`／`model::test::report_counts_and_json_contract` | 單元 | 預設 | 六筆涵蓋各處置變體的合成 `InstanceOutcome` | `report.recompute_counts()`、`serde_json::to_value(&report)` | 斷言計數與 JSON 鍵值符合契約 | 無 |
