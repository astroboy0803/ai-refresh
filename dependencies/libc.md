# libc

## 基本資訊

| 項目 | 內容 |
|---|---|
| 類別 | Rust 直接依賴 |
| 精確版本與來源 | `libc@0.2.191`（`Cargo.toml` 精確鎖定 `=0.2.191`）；來源 `registry+https://github.com/rust-lang/crates.io-index`；`Cargo.lock` checksum `65cd87c9a6d60536580b316ad985726104730a5151c99845f2490428ef91240a` |
| 用途 | 於 `src/tools.rs` 呼叫 POSIX `flock`、於 `src/host.rs` 呼叫 `isatty`/`ttyname`、於 `src/host/process.rs` 呼叫 macOS `sysctl(KERN_PROCARGS2)`、`proc_pidpath` 與 `kill(pid, 0)` |
| 查證方式與日期 | 2026-12-16；已核對 `Cargo.toml`、`Cargo.lock`、`src/tools.rs`、`src/host.rs` 與 `src/host/process.rs` |

### 官方文件

- crates.io：`https://crates.io/crates/libc/0.2.191`

### 已核對契約與限制

- 不可由標準庫替代理由：Rust 標準庫不直接暴露 POSIX `flock`、`ttyname` 與 macOS `KERN_PROCARGS2`／`proc_pidpath` 系統呼叫。
- 涉及 `unsafe` FFI 呼叫處須嚴格維持有界緩衝區與有效指標檢查；macOS／Linux 實機系統呼叫行為尚未實機驗收。

### 適用 Patch

無。

## 基本使用方式

於 `Cargo.toml` 精確鎖定 `libc = "=0.2.191"`。
