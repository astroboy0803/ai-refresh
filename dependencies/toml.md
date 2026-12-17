# toml

## 基本資訊

| 項目 | 內容 |
|---|---|
| 類別 | Rust 直接依賴 |
| 精確版本與來源 | `toml@0.8.23`（`Cargo.toml` 精確鎖定 `=0.8.23`）；來源 `registry+https://github.com/rust-lang/crates.io-index`；`Cargo.lock` checksum `dc1beb996b9d83529a9e75c17a1686767d148d70663143c7854d8b4a09ced362` |
| 用途 | 於開發驗收工具 `src/bin/coverage-gate.rs` 解析 `config/coverage.toml` |
| 查證方式與日期 | 2026-12-16；已核對 `Cargo.toml`、`Cargo.lock`、`config/coverage.toml` 與 `src/bin/coverage-gate.rs` |

### 官方文件

- crates.io：`https://crates.io/crates/toml/0.8.23`

### 已核對契約與限制

- 不可由標準庫替代理由：Rust 標準庫不內建 TOML 解析器；用於讀取結構化覆蓋率門檻設定（`minimum_line_coverage`、`report`、`exclude`）。
- 所有建置與測試須加上 `--locked` 以 `Cargo.lock` 為準。

### 適用 Patch

無。

## 基本使用方式

於 `Cargo.toml` 精確鎖定 `toml = "=0.8.23"`，透過 `toml::from_str::<Config>` 讀取 `config/coverage.toml`。
