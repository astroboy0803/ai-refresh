# Host 使用範例

## 使用原則

- 範例以合成輸入示範 `CallerContext` 與安全轉義介面，不觸發任何真實 `tmux` 或 `iTerm2` 呼叫。

## 安全轉義重啟命令

### 轉義含空白與單引號的工作目錄

說明：

確保原位重啟命令在任意工作目錄名稱下皆不發生 shell 展開或注入。

規格依據：

- `HST-05`

前置條件：

- 已取得已驗證之 `cwd` 與續接命令。

操作方式：

```rust
use ai_refresh::host::shell_escape_posix;

let escaped = shell_escape_posix("/workspace/team's demo").unwrap();
assert_eq!(escaped, "'/workspace/team'\\''s demo'");
```

預期結果：

- 回傳 POSIX 單引號安全轉義結果，可直接拼入 `cd -- <escaped>`。
