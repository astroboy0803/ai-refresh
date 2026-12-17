# coverage-gate 測試規格

## 驗收原則

- 遵循 [SDD 規範](../../../standards/sdd/standard.md#line-coverage-gate) 與 [專案測試要求](../../../standards/project/testing.md)。
- 100% 離線單元測試，以合成 JSON 報告與暫存目錄檔案驗證。

## 測試範圍：逐檔門檻與未載入 0% 判定

### COV-GATE-T01：單檔低於 90% 或未載入即失敗，不得以平均抵銷

對應規格：[specs/bin/coverage-gate/spec.md](spec.md) `COV-GATE-01`、`COV-GATE-02`

#### Given

- 兩個正式檔：檔案 A 為 `98%`、檔案 B 為 `89.9%`（平均 `93.95%`）；以及另一組包含未載入正式檔 C 的案例。

#### When

- 呼叫 gate 評估函式。

#### Then

- 兩組皆回傳失敗（非零結束碼），並明列未達標檔案與實際百分比（C 為 `0.0%`）。

## 測試實作

### 案例追溯

| 案例 ID | 測試檔案與名稱 | 測試類型 | 執行類別 | 前置資料與失敗控制 | 實際呼叫 | 結果與副作用檢查 | 測試後清理 |
|---|---|---|---|---|---|---|---|
| COV-GATE-T01 | `src/bin/coverage-gate/test.rs`／`test::rejects_single_file_below_90_or_unloaded` | 單元 | 預設 | 合成 `llvm-cov` JSON 與檔案清單 | `evaluate_gate(&cfg, &files, &report)` | 斷言回傳失敗且未載入檔為 `0.0%` | 無 |
| COV-GATE-T02 | `tests/coverage.rs`／`gate_scans_nested_sources` | 整合 | 預設 | `TempDir` 建立巢狀 `src/a/x.rs`、`test.rs`、`src/main.rs` 與合成報告 | 執行 `coverage-gate` binary | 驗證排除 `test.rs`、90% 通過及未載入 `src/main.rs` 以 `0.00%` 失敗 | 自動刪除 `TempDir` |
