# coverage-run 規格

## 摘要

開發驗收命令（`src/bin/coverage-run.rs`），依 `config/coverage.toml` 以 `--locked` 執行 LLVM source-based coverage 離線測試並匯出 JSON 覆蓋率報告。

## 職責與邊界

本目標負責：

- 讀取 `config/coverage.toml` 的量測命令、納入範圍與輸出路徑。
- 以隔離暫存目錄收集 `.profraw`、透過 `llvm-profdata` 合併並以 `llvm-cov export` 產出覆蓋率 JSON。
- 嚴格只執行預設離線測試（不執行 `#[ignore]` 顯式實機測試）。

本目標不負責：

- 判定是否達 90% 門檻（由 `coverage-gate` 負責）。

## 公開介面

### `cargo run --locked --bin coverage-run`

執行離線覆蓋率收集並輸出 JSON 報告，成功回傳結束碼 `0`，工具缺失或測試失敗回傳非零結束碼。

對應規格：`COV-RUN-01`

## 行為規格

#### COV-RUN-01：讀取設定與離線覆蓋率收集

- 讀取 `config/coverage.toml`（不硬編碼於程式碼中）。
- 清除舊暫存 `.profraw`，以 `RUSTFLAGS=-Cinstrument-coverage` 執行 `cargo test --locked`，輸出 JSON 至設定指定路徑。

## 實作設計

| 項目 | 內容 |
|---|---|
| 程式位置 | `src/bin/coverage-run.rs` |
| 執行平台與必要能力 | Rust toolchain 含 `llvm-tools-preview`（`llvm-profdata`、`llvm-cov`） |
