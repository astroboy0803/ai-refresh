# clap

## 基本資訊

| 項目 | 內容 |
|---|---|
| 類別 | Rust 直接依賴 |
| 精確版本與來源 | `clap@4.6.10`（`Cargo.toml` 精確鎖定 `=4.6.10`，`features = ["derive"]`）；來源 `registry+https://github.com/rust-lang/crates.io-index`；`Cargo.lock` checksum `50066ca966813ca8957ee15361752f19424a8ff620dbe9c8993d9f99d99b04b3` |
| 用途 | 於 `src/cli.rs` 解析 `ai-refresh [codex\|claude\|agy]` 位置參數、旗標互斥驗證（`conflicts_with_all`、`requires`、`range(1..=3600)`）與 `--help`/`--version` |
| 查證方式與日期 | 2026-12-16；已核對 `Cargo.toml`、`Cargo.lock` 與 `src/cli.rs` 實際使用契約 |

### 官方文件

- crates.io：`https://crates.io/crates/clap/4.6.10`

### 已核對契約與限制

- 不可由標準庫替代理由：標準庫 `std::env::args_os` 不提供宣告式旗標互斥、`ValueEnum` 解析與數值範圍驗證。
- 所有建置與測試須加上 `--locked` 以 `Cargo.lock` 為準。

### 適用 Patch

無。

## 基本使用方式

於 `Cargo.toml` 以 `clap = { version = "=4.6.10", features = ["derive"] }` 鎖定版本，並以 `Args::try_parse_from` 解析參數（不直接終止行程，便於測試覆蓋）。
