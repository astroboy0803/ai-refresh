# coverage-gate 規格

## 摘要

開發驗收命令（`src/bin/coverage-gate.rs`），依 `config/coverage.toml` 檢查 `src/` 全部正式 Rust 檔案之逐檔 Line coverage 是否達到 **90%** 門檻；未載入檔案以 `0%` 計，任一檔案未達門檻回傳非零結束碼。

## 職責與邊界

本目標負責：

- 掃描 `src/` 全部正式 `.rs` 檔案（排除獨立 `test.rs` 與 `config/coverage.toml` 明確核准排除項目）。
- 比對 `llvm-cov` JSON 報告之逐檔 Line coverage；未出現在報告中之正式檔案以 `0.0%` 計算，絕不以整體平均抵銷單檔不足。
- 印出逐檔百分比表，全部達標回傳 `0`，任一未達 90% 回傳非零結束碼 `1`。

本目標不負責：

- 執行測試（由 `coverage-run` 負責）。

## 公開介面

### `cargo run --locked --bin coverage-gate`

檢查逐檔覆蓋率門檻。

對應規格：`COV-GATE-01`、`COV-GATE-02`

## 行為規格

#### COV-GATE-01：逐檔 90% 判定與未載入 0% 規則

- 每個納入範圍的正式檔案皆須個別滿足 `line_coverage >= 90.0%`。
- 存在於 `src/` 但未出現於報告中的檔案視為 `0.0%`（未通過）。

#### COV-GATE-02：核准排除項目僅來自集中設定

- 僅尊重 `config/coverage.toml` 內明列並附理由的排除清單，不解析原始碼註解排除。

## 實作設計

| 項目 | 內容 |
|---|---|
| 程式位置 | `src/bin/coverage-gate.rs` |
| 執行平台與必要能力 | 純 Rust 離線讀取 JSON 與 `config/coverage.toml` |
