# AtomicFile 使用範例

## 使用原則

- 範例寫入暫存路徑，不觸碰真實使用者目錄。

## 原子寫入安全檔案

規格依據：`AF-01`

```rust
use ai_refresh::tools::atomic_file::write_atomic_0600;
use std::path::Path;

write_atomic_0600(Path::new("/tmp/ai-refresh-demo.json"), br#"{"ok":true}"#)?;
```

預期結果：

- 目標檔以 `0600` 權限完整落盤，不會出現半寫入狀態。
