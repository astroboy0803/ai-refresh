# tempfile

## 基本資訊

| 項目 | 內容 |
|---|---|
| 類別 | Rust 開發依賴（`dev-dependencies`） |
| 精確版本與來源 | `tempfile@3.27.0`（`Cargo.toml` 精確鎖定 `=3.27.0`）；來源 `registry+https://github.com/rust-lang/crates.io-index`；`Cargo.lock` checksum `32497e9a4c7b38532efcdebeef879707aa9f794296a4f0244f6f69e9bc8574bd` |
| 用途 | 於離線單元測試（`src/host/test.rs`、`src/engine/test.rs`）建立隔離暫存目錄供合成 `/proc` 樹與隔離鎖檔使用，測試結束自動清理 |
| 查證方式與日期 | 2026-12-16；已核對 `Cargo.toml`、`Cargo.lock`、`src/host/test.rs` 與 `src/engine/test.rs` |

### 官方文件

- crates.io：`https://crates.io/crates/tempfile/3.27.0`

### 已核對契約與限制

- 不可由標準庫替代理由：標準庫不提供具唯一隨機命名且 RAII 自動清理的暫存目錄，可避免測試殘留或互相干擾。
- 僅列入 `[dev-dependencies]`，不編譯進入正式 `ai-refresh` binary。

### 適用 Patch

無。

## 基本使用方式

於測試中呼叫 `tempfile::tempdir()` 取得自動清理的 `TempDir`。
