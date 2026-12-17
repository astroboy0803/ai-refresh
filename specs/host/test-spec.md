# Host 終端機宿主與行程檢視測試規格

## 驗收原則

- 遵循 [SDD 規範](../../standards/sdd/standard.md#開發與測試) 與 [專案測試要求](../../standards/project/testing.md)。
- 所有預設測試必須 100% 離線，透過假 `CommandRunner` 與暫存目錄合成 `procfs` 執行，絕不呼叫真實 `tmux` 或 `osascript`。

## 測試範圍：探索、去重、呼叫者排除與安全轉義

### HST-T01：`tmux` pane 清單解析與無 server 降級

對應規格：[specs/host/spec.md](spec.md) `HST-01`

測試目標：

驗證 `TmuxHost` 正確解析 tab 分隔之 `list-panes` 輸出，且在 `no server running` 時回傳空清單與 warning 而非錯誤。

#### Given

- 假 `CommandRunner` 分別回傳兩筆合法 `tmux list-panes` 紀錄與一次 `no server running` 錯誤。

#### When

- 呼叫 `TmuxHost::list_targets()`。

#### Then

- 合法輸出解析出正確的 `pane_id`、`tty`、`pane_pid`、`cwd`、`title`。
- `no server running` 回傳空清單並附帶一筆 warning。

### HST-T02：macOS `iTerm2` 探索排除內嵌 `tmux` client 與權限拒絕降級

對應規格：[specs/host/spec.md](spec.md) `HST-02`

測試目標：

驗證 `Iterm2Host` 排除執行 `tmux` client 的 session，且遇到 Automation 權限錯誤（`-1743`）時優雅降級回傳 warning。

#### Given

- 假 `iTerm2` 回傳兩個 session：其一 TTY 執行 `tmux attach`，另一 TTY 直連執行 `codex`。
- 另設一組假 `osascript` 回傳 `-1743` 權限拒絕。

#### When

- 呼叫 `Iterm2Host::list_targets()`。

#### Then

- 第一組僅保留直連 `codex` 的 session，內嵌 `tmux` 的 session 被排除。
- 第二組回傳空清單與包含權限指引的 warning。

### HST-T03：呼叫者多維排除（PID 祖先、環境變數、TTY）

對應規格：[specs/host/spec.md](spec.md) `HST-04`

測試目標：

確認任一維度命中呼叫者即回傳 `true`，無一命中則回傳 `false`。

#### Given

- 合成 `CallerContext`（祖先 PID `{100, 200, 300}`、`TMUX_PANE=%2`、`ITERM_SESSION_ID=w0t0p0:UUID-A`、TTY `/dev/ttys005`）。

#### When

- 針對四種分別只命中單一維度的目標與一個完全無關目標呼叫 `matches()`。

#### Then

- 前四個目標皆回傳 `true`；無關目標回傳 `false`。

### HST-T04：POSIX Shell 參數安全轉義與不安全控制字元拒絕

對應規格：[specs/host/spec.md](spec.md) `HST-05`

測試目標：

驗證包含空白、單引號、`$()`、分號的路徑會被安全單引號轉義，且含 `\n` 或 `\0` 的輸入被拒絕。

#### Given

- 路徑 `/tmp/my 'repo' $(whoami); rm -rf /` 與含換行符的惡意字串。

#### When

- 呼叫 `shell_escape_posix()`。

#### Then

- 第一筆回傳安全單引號包裹結果，不含未轉義展開風險。
- 含 `\n`／`\0` 的輸入回傳 `Err(HostError::UnsafeInput)`。

### HST-T05：合成 `/proc` 行程樹解析 `cmdline`、`cwd`、`exe`（含 deleted 標記）

對應規格：[specs/host/spec.md](spec.md) `HST-03`

測試目標：

驗證 Linux `procfs` 解析器能正確讀取合成暫存目錄中的 `cmdline`、`cwd` 與標記 `(deleted)` 的 `exe`。

#### Given

- 於 `TempDir` 建立合成 `/proc/4242/cmdline`（NUL 分隔）、`cwd` symlink 與 `exe` 資訊。

#### When

- 呼叫 `ProcessInspector` 的 `procfs` 解析函式。

#### Then

- 精確回傳 `argv`、`cwd` 與 `exe_deleted` 旗標。

## 測試實作

### 案例追溯

| 案例 ID | 測試檔案與名稱 | 測試類型 | 執行類別 | 前置資料與失敗控制 | 實際呼叫 | 結果與副作用檢查 | 測試後清理 |
|---|---|---|---|---|---|---|---|
| HST-T01 | `src/host/test.rs`／`host::test::tmux_binding_rejects_broadcast_and_wrong_device` | 單元 | 預設 | 假 `CommandRunner` 注入 `display-message` 輸出（`on`/`off`/空值） | `TmuxHost::bound("%3", tty)` | 驗證拒絕廣播同步 pane 與錯誤 TTY | 無 |
| HST-T02 | `src/host/test.rs`／`host::test::foreground_inventory` | 單元 | 預設 | 假 `osascript`、假 `lsof`、合成 `ps` 與 `ProcessInspector` | `Iterm2Host::query`、`process::mac_table`、`inventory` | 驗證 `iTerm2` 排除內嵌 `tmux`、`cwd`/版本萃取、`tmux` 多前景過濾 | 無 |
| HST-T03 | `src/host/test.rs`／`host::test::caller_context_matches_all_identifiers` | 單元 | 預設 | 合成 `CallerContext` 與五組目標 | `caller.matches(...)` | 驗證四維命中與一組不命中 | 無 |
| HST-T04 | `src/host/test.rs`／`host::test::shell_escape_prevents_injection_and_rejects_newlines` | 單元 | 預設 | 含特殊字元與控制字元字串 | `shell_escape_posix(s)` | 驗證轉義字串與控制字元拒絕 | 無 |
| HST-T05 | `src/host/test.rs`／`host::test::synthetic_procfs_reads_tty_argv_cwd_exe_and_child_tree` | 單元 | 預設 | `TempDir` 合成 `/proc/<pid>` | `ProcInspector::inspect_root(tty)` | 驗證 `argv`、`cwd`、`exe_deleted` 與子行程樹 | 自動刪除 `TempDir` |
| HST-T06 | `src/host/test.rs`／`host::test::mac_boundaries` | 單元 | 預設 | 合成 `KERN_PROCARGS2` 位元組緩衝區 | `process::mac_args(&raw)` | 驗證正常解碼與截斷緩衝區拒絕 | 無 |
