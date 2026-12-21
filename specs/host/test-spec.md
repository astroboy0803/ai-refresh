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

### HST-T07：每輪共用 `ps` 快照、只深查目標程序、限制並行與 `session:window.pane` 解析

對應規格：[specs/host/spec.md](spec.md) `HST-01`、`HST-03`

測試目標：

驗證單輪盤點 10+ 個終端機節點時僅呼叫 1 次系統 `ps`、不對非目標工具（如 `zsh`、`vim`、`python`）執行 `lsof`/`sysctl` 深查、並行查詢受上限約束、正確解析 `tmux` `session:window.pane`，且正式操作二次複核時繞過快取重新查證。

#### Given

- 假 `CommandRunner` 與計數器，模擬 12 個 `tmux` pane（僅 2 個執行目標 AI CLI，其餘 10 個為一般 shell／編輯器），含 `session_name:window_index.pane_index` 欄位。

#### When

- 執行一輪 `TmuxHost::list()` 盤點，再針對其中 1 個目標實例觸發正式操作前二次複核。

#### Then

- 盤點輪次內 `ps` 呼叫次數為 `1`；深層屬性查詢（如 `lsof`）僅針對 2 個目標工具及其必要關聯行程執行，其餘 10 個無關 pane 為 `0` 次。
- `DiscoveredInstance` 正確保留 `pane_id` 與 `session:window.pane` 顯示位置。
- 正式操作前二次複核重新呼叫最新行程查詢（不沿用舊快照）。

### HST-T08：macOS 舊執行檔被替換時補列未確認候選且禁止僅靠名稱重啟

對應規格：[specs/host/spec.md](spec.md) `HST-03`、[specs/engine/spec.md](../engine/spec.md) `ENG-01`、`ENG-03`

測試目標：

驗證在 macOS 上當目標工具舊執行檔已被替換導致 `exe_path` 失效或標記刪除時，盤點仍可依可信前景行程與 TTY 資料補列為未確認候選（不漏列於 `--status`），但在 `--dry-run`／`refresh`／`--reload` 下絕不因名稱匹配而放行重啟。

#### Given

- 合成 macOS 盤點環境：1 個 `tmux` pane 內有位於 `pane_pid` 祖先鏈下的前景行程（同 TTY、`argv`/`comm` 指向 `codex`／`claude`／`agy`），但其 `exe_path` 因舊檔已被替換而無法取得或已失效（`None`／`exe_deleted = true`）。

#### When

- 執行盤點（`--status`）以及預演／正式寫入流程（`--dry-run`、`refresh`、`--reload`）。

#### Then

- `--status` 確實補列出該未確認候選實例（不靜默漏列），並標示實際版本／路徑未確認。
- `--dry-run`、`refresh` 與 `--reload` 一律保守略過該未確認候選（`Skipped(Unsupported)`，不更新、零送鍵），絕不僅靠行程名稱放行重啟。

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
| HST-T07 | `src/host/test.rs`／`host::test::batch_query_scales_by_round_not_panes`、`mixed_mac_inventory_lists_all_foreground_tools` | 單元 | 預設 | 假 `CommandRunner` 計數器與多組混合 `tmux` pane（含 `session:window.pane`） | `TmuxHost::scan`、`ProcInspector` | 斷言單輪 `ps` 共用不隨 pane 數線性暴增、非目標程序零深查、並行受控、二次複核重新查證 | 無 |
| HST-T08 | `src/host/test.rs`／`host::test::mac_missing_image_stays_visible_without_executable`、`src/engine/test.rs`／`engine::test::hint_only_is_never_a_write_target_or_caller_authority` | 單元／整合 | 預設 | macOS 舊執行檔已被替換（`exe_path` 缺漏或失效）但同 TTY 前景行程與 `pane_pid` 祖先鏈可信 | `TmuxHost::scan`、`RefreshEngine::with_dependencies` | 斷言 `--status` 補列未確認候選不漏列，且寫入／預演／`--reload` 一律拒絕僅靠名稱重啟（`Skipped(Unsupported)`、零送鍵、亦不作為呼叫者授權依據） | 無 |
