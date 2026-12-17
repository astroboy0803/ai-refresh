# FileLock 使用範例

## 使用原則

- 範例使用暫存目錄路徑，不寫入使用者正式設定目錄。

## 取得單實例鎖

### 避免並行執行衝突

規格依據：`FL-01`、`FL-02`

```rust
use ai_refresh::tools::file_lock::FileLock;
use std::path::Path;

let _guard = FileLock::try_acquire(Path::new("/tmp/ai-refresh-demo.lock"))?;
```

預期結果：

- 取得獨佔鎖；若已有其他行程持有，立即回傳 `LockError::Busy`。
