# AtomicFile 原子寫檔測試規格

## 驗收原則

- 遵循 [SDD 規範](../../../standards/sdd/standard.md#開發與測試) 與 [專案測試要求](../../../standards/project/testing.md)。
- 僅於暫存目錄執行，100% 離線。

## 測試範圍：原子覆寫與權限

### AF-T01：原子寫入新檔與覆寫既有檔並維持 0600 權限

對應規格：[specs/tools/atomic_file/spec.md](spec.md) `AF-01`、`AF-02`

#### Given

- 暫存目錄與一筆既有檔案。

#### When

- 呼叫 `write_atomic_0600` 寫入新內容。

#### Then

- 檔案內容為新內容、權限為 `0600`，同目錄無殘留暫存檔。

## 測試實作

### 案例追溯

| 案例 ID | 測試檔案與名稱 | 測試類型 | 執行類別 | 前置資料與失敗控制 | 實際呼叫 | 結果與副作用檢查 | 測試後清理 |
|---|---|---|---|---|---|---|---|
| AF-T01 | `src/bin/coverage-run/test.rs`／`test::builds_locked_offline_coverage_plan`、`tests/coverage.rs`／`sysroot_coverage_pipeline` | 單元／整合 | 預設 | `TempDir` 報告輸出路徑 | `ai_refresh::tools::write_atomic_0600(&config.report, &report)` | 斷言內容完整原子落盤且無殘留暫存檔 | 自動刪除 `TempDir` |
