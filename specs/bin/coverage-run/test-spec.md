# coverage-run 測試規格

## 驗收原則

- 遵循 [SDD 規範](../../../standards/sdd/standard.md#line-coverage-gate) 與 [專案測試要求](../../../standards/project/testing.md)。
- 單元測試透過假命令執行器驗證設定解析與參數組裝，100% 離線。

## 測試範圍：設定載入與命令組裝

### COV-RUN-T01：解析 `config/coverage.toml` 並組裝 `--locked` 離線量測命令

對應規格：[specs/bin/coverage-run/spec.md](spec.md) `COV-RUN-01`

#### Given

- 合法 `config/coverage.toml` 內容與假命令執行器。

#### When

- 呼叫設定解析與執行流程。

#### Then

- 產生含 `--locked` 且不含 `--ignored` 的測試命令，並將報告輸出至設定路徑。

## 測試實作

### 案例追溯

| 案例 ID | 測試檔案與名稱 | 測試類型 | 執行類別 | 前置資料與失敗控制 | 實際呼叫 | 結果與副作用檢查 | 測試後清理 |
|---|---|---|---|---|---|---|---|
| COV-RUN-T01 | `src/bin/coverage-run/test.rs`／`test::builds_locked_offline_coverage_plan` | 單元 | 預設 | 載入 `config/coverage.toml` 與假執行閉包 | `measure(&config, tmp, "llvm", runner)` | 驗證 `cargo test --locked --offline --message-format=json`、`RUSTFLAGS=-C instrument-coverage`、`llvm-profdata`/`llvm-cov` 與報告落盤 | 自動刪除 `TempDir` |
