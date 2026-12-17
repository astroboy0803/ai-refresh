# FileLock 單實例鎖規格

## 摘要

提供基於 POSIX `flock(LOCK_EX | LOCK_NB)` 的跨行程非阻塞單實例獨佔鎖（`src/tools.rs`），防止多個 `ai-refresh` 同時對同一批終端機執行更新與原位重啟。

## 職責與邊界

本目標負責：

- 建立父目錄並以 `0600` 權限開啟鎖檔案。
- 以非阻塞獨佔模式取得 `flock` 鎖；若已被其他行程持有，立即回傳 `LockError::Busy`。
- 透過 RAII `Drop` 於行程正常結束或發生錯誤時自動釋放鎖。

本目標不負責：

- 阻塞等待、排隊或強制刪除他人的鎖檔。

## 依賴與前置條件

| 依賴或條件 | 用途 | 無法使用時的結果 |
|---|---|---|
| `libc`（[dependencies/libc.md](../../../dependencies/libc.md)） | 呼叫 POSIX `flock` | 編譯期依賴 |

## 引用方式

| 項目 | 內容 |
|---|---|
| 封裝形式 | Rust 模組 `ai_refresh::tools` |
| 加入方式 | `src/lib.rs` 匯出 `pub mod tools;` |
| 引用方式 | 呼叫 `ai_refresh::tools::FileLock::try_acquire(path)`；用法範例見 [examples.md](examples.md) |

## 公開介面

### `FileLock::try_acquire(path: &Path) -> io::Result<FileLock>`

嘗試非阻塞取得獨佔檔案鎖；衝突時回傳 `io::ErrorKind::WouldBlock`。

對應規格：`FL-01`、`FL-02`

## 行為規格

#### FL-01：非阻塞獨佔取鎖與衝突回傳 `Busy`

- 首次取鎖成功回傳持有 `File` 的 `FileLock`（權限 `0600`）。
- 鎖尚被持有時再次呼叫 `try_acquire`，立即回傳 `Err(LockError::Busy)`，不阻塞等待。

#### FL-02：RAII 自動釋放與可重複取得

- `FileLock` 釋放（`drop`）後，後續呼叫 `try_acquire` 可重新取得鎖。

## 實作設計

| 項目 | 內容 |
|---|---|
| 程式位置 | `src/tools.rs` |
| 執行平台與必要能力 | POSIX（macOS 與 Linux） |
