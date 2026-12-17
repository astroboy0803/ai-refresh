# serde / serde_json

## 基本資訊

| 項目 | 內容 |
|---|---|
| 類別 | Rust 直接依賴 |
| 精確版本與來源 | `serde@1.0.230`（`Cargo.toml` 精確鎖定 `=1.0.230`，`features = ["derive"]`，checksum `8437a8b4601ee770ce0c773480d21c760ee62f8fd64acfa662c4ab70a984f7a9`）；`serde_json@1.0.157`（`Cargo.toml` 精確鎖定 `=1.0.157`，checksum `debc07d7854b58dfc9e9b75c1ed833dbc8fa7e5a1458fc0c7e33d217567eb9cc`）；來源 `registry+https://github.com/rust-lang/crates.io-index` |
| 用途 | 於 `src/model.rs` 與 `src/cli.rs` 序列化 `--format json` 報告（`RefreshReport`），並於 `src/bin/coverage-gate.rs` 解析 `llvm-cov` JSON 報告 |
| 查證方式與日期 | 2026-12-16；已核對 `Cargo.toml`、`Cargo.lock`、`src/model.rs`、`src/cli.rs` 與 `src/bin/coverage-gate.rs` |

### 官方文件

- crates.io：`https://crates.io/crates/serde/1.0.230`、`https://crates.io/crates/serde_json/1.0.157`

### 已核對契約與限制

- 不可由標準庫替代理由：Rust 標準庫不內建 JSON 序列化與反序列化；手寫 JSON 轉義易產生格式漏洞。
- 所有建置與測試須加上 `--locked` 以 `Cargo.lock` 為準。

### 適用 Patch

無。

## 基本使用方式

於 `Cargo.toml` 精確鎖定 `serde = { version = "=1.0.230", features = ["derive"] }` 與 `serde_json = "=1.0.157"`。
