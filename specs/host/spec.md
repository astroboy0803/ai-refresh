# Host 終端機宿主與行程檢視規格

## 摘要

定義終端機宿主抽象（`TerminalHost`）與作業系統行程檢視抽象（`ProcessInspector`），支援 macOS／Linux 的 `tmux` 以及 macOS 直連 `iTerm2` 探索、內嵌 `tmux` 去重、呼叫者識別、畫面擷取、綁定核對與安全按鍵送出（`src/host.rs`、`src/host/process.rs`）。

## 職責與邊界

本目標負責：

- 探索 `tmux` 所有 session／window／pane（macOS 與 Linux）。
- 探索 macOS 直連 `iTerm2` 所有 window／tab／session，並自動排除正在執行 `tmux` client 的 session 以防重複操作。
- 透過作業系統行程表（macOS：`/bin/ps` + `libc::sysctl(KERN_PROCARGS2)` + `libc::proc_pidpath` + `/usr/sbin/lsof -F0n`；Linux：`/proc/<pid>/stat`、`/proc/<pid>/cmdline`、`/proc/<pid>/cwd`、`/proc/<pid>/exe`）關聯每個終端機 TTY 上的目標工具主行程、子行程、執行檔實體路徑、`argv` 與 `cwd`。
- 透過多維比對（PID 祖先鏈、`$TMUX_PANE`、`$ITERM_SESSION_ID`、呼叫者 TTY）精確識別呼叫者自身。
- 提供讀取可見終端機畫面（`capture_screen`）與向指定 pane／session 送出按鍵或命令（`send_keys`／`send_command`）的受控介面。

本目標不負責：

- 判定特定 AI CLI 的閒置或授權狀態語意（由 `tool` 負責）。
- 決定是否執行更新、重啟或復原（由 `engine` 負責）。

## 使用情境

| 使用者或呼叫端 | 使用時機 | 要完成的結果 |
|---|---|---|
| `engine` 模組 | 盤點或重啟各終端機內的 AI CLI | 取得統一的 `PaneSnapshot`、擷取畫面與執行原位輸入 |

## 依賴與前置條件

| 依賴或條件 | 用途 | 無法使用時的結果 |
|---|---|---|
| `tmux` CLI（[dependencies/tmux.md](../../dependencies/tmux.md)） | 列出 panes、擷取畫面、送出按鍵 | 若 `tmux` 未安裝或無執行中 server，回報空清單與非致命 warning |
| `osascript` + `iTerm2`（[dependencies/iterm2.md](../../dependencies/iterm2.md)） | 僅限 macOS：列出原生 iTerm2 sessions、讀取 `contents`、執行 `write` | 若非 macOS、`iTerm2` 未執行或缺少 Automation 權限，回報空清單與明確 warning，不中斷 `tmux` |
| `libc`（[dependencies/libc.md](../../dependencies/libc.md)） | 取得當前 PID、父 PID、控制終端機 TTY 名稱 | 編譯期依賴 |

## 引用方式

| 項目 | 內容 |
|---|---|
| 封裝形式 | Rust 模組 `ai_refresh::host` |
| 加入方式 | `src/lib.rs` 匯出 `pub mod host;` |
| 引用方式 | 透過 `TerminalHost` 與 `ProcessInspector` trait 使用；用法範例見 [examples.md](examples.md) |

## 公開介面

### 公開項目摘要

| 名稱 | 類型 | 用途 | 對應規格 | 必要內部流程 |
|---|---|---|---|---|
| `TerminalHost` | `trait` | 探索終端機節點、擷取畫面、送出按鍵／命令 | `HST-01`、`HST-02`、`HST-05` | 無 |
| `ProcessInspector` | `trait` | 查詢行程樹、PID 祖先、TTY、`cwd`、`argv` 與執行檔 realpath | `HST-03`、`HST-04` | 無 |
| `CallerContext::detect` | 公開函式 | 偵測當前 `ai-refresh` 自身的呼叫者識別特徵 | `HST-04` | 無 |

## 行為規格

### 公開行為

#### HST-01：`tmux` 宿主探索與操作（macOS／Linux）

適用條件：

- 系統已安裝 `tmux` 且有執行中的 `tmux` server。

輸入或觸發：

- `TmuxHost::list_targets()`、`capture_screen(target_id)`、`send_keys(target_id, keys)`、`send_command(target_id, cmd)`。

行為規則：

- 使用固定 tab 分隔格式執行 `tmux list-panes -a -F "#{pane_id}\t#{pane_tty}\t#{pane_pid}\t#{session_name}:#{window_index}.#{pane_index}"`（保留 `pane_id` 作為穩定操作鍵，同時提供 `session:window.pane` 供繁中表格呈現）。
- 擷取畫面使用 `tmux capture-pane -p -t <pane_id> -S -50`。
- 送鍵前必須透過 `tmux display-message -p -t <pane_id> "#{pane_id}\t#{pane_tty}\t#{synchronize-panes}\t#{pane_in_mode}\t#{pane_dead}"` 驗證目標 pane 仍綁定原 TTY、未啟用 `synchronize-panes`（拒絕廣播同步 pane）、不在 copy-mode（`pane_in_mode == 0`）且未死亡（`pane_dead == 0`）。
- 送出文字指令使用 `tmux send-keys -t <pane_id> -l -- <command> ; send-keys -t <pane_id> Enter`，並拒絕任何含控制字元之輸入。
- 若 `tmux` 不可用或無執行中 server，回傳錯誤供 `engine` 經 `sanitize` 轉為非致命 warning。

輸出與副作用：

- `list_targets` 與 `capture_screen` 為純唯讀；`send_keys`／`send_command` 僅在 `engine` 通過所有安全閘門後呼叫。

失敗或禁止行為：

- 禁止呼叫 `tmux kill-pane`、`tmux kill-window`、`tmux kill-session` 或 `tmux respawn-pane`。

#### HST-02：macOS 直連 `iTerm2` 探索、去重與操作

適用條件：

- 作業系統為 macOS（`cfg!(target_os = "macos")`）且 `iTerm2` 正在執行。

輸入或觸發：

- `Iterm2Host::list_targets()`、`capture_screen(session_id)`、`send_keys(session_id, keys)`、`send_command(session_id, cmd)`。

行為規則：

- 非 macOS 平台直接回傳空清單，不呼叫 `osascript`。
- 透過 `osascript`（AppleScript / JXA）先檢查 `iTerm2` 是否正在執行（避免喚起未開啟的 `iTerm2` App）。
- 讀取每個 session 的 `unique ID`（`get unique ID of s`，作為 `target_id`）、`tty`（`get tty of s`）與 `contents`（可見畫面文字）。
- **內嵌 `tmux` 去重規則**：結合 `ProcessInspector` 檢查該 session TTY 上之行程樹；若存在 `tmux` client 行程（例如 `argv[0]` 基礎名稱為 `tmux`），將該 `iTerm2` session 標記為 `is_tmux_client = true` 並排除於直連管理清單之外，交由 `TmuxHost` 逐 pane 管理。
- 寫入操作透過 `deliver(id, tty, cmd, ...)` 在同一 AppleScript 內原子核對 `tty of s` 仍符合預期 TTY 後才呼叫 `write text`，否則回報 `tty changed` 拒絕寫入；直接呼叫不帶預期 TTY 的 `send_keys`／`send_command` 一律拒絕。
- 若 `osascript` 執行失敗（例如缺少 Automation 權限）或 `iTerm2` 未執行，回傳明確錯誤由 `engine` 收入 warning，不中斷 `tmux` 流程。

輸出與副作用：

- 不得自動啟動未執行中的 `iTerm2`；不得關閉視窗、分頁或 session。

失敗或禁止行為：

- 禁止管理已經附掛 `tmux` client 的 `iTerm2` session。

#### HST-03：跨平台行程樹、執行檔路徑與 `cwd` 解析

適用條件：

- 針對指定 TTY 或根 PID 查詢前景與子孫行程。

輸入或觸發：

- `ProcessInspector::inspect_tty(tty)`。

行為規則：

- 解析同一 TTY 上的行程父子關係，辨識符合 `codex`、`claude` 或 `agy` 的目標主行程（比對執行檔基礎名稱或已知 Node／wrapper 啟動入口）。
- **macOS 舊執行檔被替換時補列未確認候選（v0.2.0）**：
  - 在 macOS 上，若目標工具的舊執行檔已在磁碟上被替換或移除，導致 `proc_pidpath`／執行檔實體路徑查詢失敗或標記失效，盤點階段**可從可信前景行程與 TTY 資料**（同 TTY、前景狀態、位於目標 `tmux` `pane_pid` 祖先鏈下之行程資訊與可信 `argv`／指令特徵）補列該實例為「未確認候選」，避免 `--status` 靜默漏列（例如 `pane_current_command` 為目標工具卻因舊執行檔路徑失效而未顯示）。
  - **嚴格禁止僅靠名稱重啟**：此類未確認候選僅供盤點與診斷呈現，**絕不可僅憑行程名稱或 `pane_current_command` 放行更新或原位重啟**；交由 `engine` 驗證時因缺少可信實體執行檔／同源路徑保證，一律保守略過（`Unsupported`）且零送鍵。
- 萃取該目標主行程的：
  - `pid`、`ppid`
  - 完整 `argv`（保留原始參數順序與空字串邊界）
  - 目前工作目錄 `cwd`（Linux 優先讀取 `/proc/<pid>/cwd`；macOS 透過 `lsof -a -d cwd -p <pid> -Fn` 取得，並以 `tmux` `pane_current_path` 作為輔助核對）
  - 執行檔實體路徑 `exe_path`（Linux 讀取 `/proc/<pid>/exe`，注意移除尾端 ` (deleted)` 標記並設定 `exe_deleted = true`；macOS 解析執行檔路徑與 symlink target）
  - 該目標主行程底下是否仍有活躍子行程（`active_child_pids`），供 `tool` 判定 `Busy`。
- **每輪共用 `ps` 快照與按需深查（v0.2.0 效能設計）**：
  - 同一輪盤點僅呼叫一次系統 `ps` 取得行程表快照並於該輪各 TTY 間共用，避免為每個終端機節點重複呼叫 `ps`。
  - 僅針對匹配目標工具（`codex`、`claude`、`agy`）及必要父／子行程執行昂貴查詢（如 macOS `lsof`、`sysctl(KERN_PROCARGS2)`、`proc_pidpath`），略過無關行程的深層查詢。
  - 並行查詢（如多 pane 畫面擷取或必要屬性查詢）須設受控並行上限，避免大量子程序併發。
  - 正式寫入操作（`refresh`、`refresh_wait`、`--reload`）前的二次複核必須繞過盤點快取即時重新查證。
- **未驗證平台聲明**：Linux `/proc` 解析於離線單元測試以合成 `procfs` 目錄樹驗證，實機行為待 P4 顯式驗收。

輸出與副作用：

- 純唯讀行程查詢，無副作用。

失敗或禁止行為：

- 當 `cwd` 無法確認或為空時，必須回傳 `cwd = None`，不得猜測當前目錄。
- 禁止將僅憑行程名稱或 `pane_current_command` 補列的未確認候選視為已驗證實體執行檔而放行重啟。

#### HST-04：多維呼叫者識別與排除

適用條件：

- 每次啟動 `ai-refresh`。

輸入或觸發：

- `CallerContext::detect()` 與 `CallerContext::matches(target)`。

行為規則：

- 收集四項呼叫者訊號：
  1. 當前 `ai-refresh` PID 及其所有祖先 PID 集合（向上追溯至 PID 1）。
  2. 環境變數 `TMUX_PANE`（若存在）。
  3. 環境變數 `ITERM_SESSION_ID`（若存在，比對完整值與冒號後 UUID 區段）。
  4. 當前程序控制終端機 TTY（由 stdin／stderr `ttyname` 取得）。
- 只要某終端機目標滿足以下任一條件，即判定為呼叫者：
  - `host == Tmux` 且 `target_id == TMUX_PANE`。
  - `host == Iterm2` 且 `ITERM_SESSION_ID` 匹配 `target_id`。
  - 目標 `tty` 與呼叫者 TTY 相同。
  - 目標 `pane_pid` 或目標工具 `pid` 位於呼叫者 PID 祖先集合內。

輸出與副作用：

- 回傳布林值；命中者交由 `engine` 標記 `SkipCaller`。

失敗或禁止行為：

- 禁止僅依單一環境變數判斷呼叫者（因使用者可能在子 shell 清除環境變數或跨 pane 呼叫）。

#### HST-05：安全 Shell 參數轉義

適用條件：

- 組合 `cd -- <cwd> && <command>` 傳送至終端機。

輸入或觸發：

- `shell_escape_posix(arg: &str) -> String`。

行為規則：

- 採用嚴格 POSIX 單引號轉義（`'...'`，內部單引號替換為 `'\''`），確保包含空白、`$()`、反引號、分號、`&`、`|`、換行字元的路徑或參數絕不會觸發非預期 shell 展開或命令注入。
- 拒絕包含 NUL 位元組（`\0`）或控制換行字元的 `cwd` 或對話 ID（回傳錯誤，中止該實例重啟）。

輸出與副作用：

- 回傳安全轉義字串。

失敗或禁止行為：

- 禁止將未經轉義的 `cwd`、對話 ID 或原始 `argv` 直接拼接成 shell 命令。

## 錯誤與失敗行為

| 情境 | 穩定錯誤或結果 | 必要資料 | 副作用與禁止行為 |
|---|---|---|---|
| `tmux` 未啟動或未安裝 | 空清單 + warning | 原因文字 | 不影響 `iTerm2` 探索 |
| `iTerm2` 未執行或無 Automation 權限 | 空清單 + warning | 權限修復提示 | 不喚起 `iTerm2`、不影響 `tmux` 探索 |
| `cwd` 或對話 ID 含 `\0`／`\n`／`\r` | 回傳 `HostError::UnsafeInput` | 拒絕原因 | 絕不送出任何終端機輸入 |

## 實作設計

### 實作位置與執行平台

| 項目 | 內容 |
|---|---|
| 程式位置 | `src/host.rs`、`src/host/process.rs` |
| 執行平台與必要能力 | Rust（2021 edition）；macOS（`tmux`、`/usr/bin/osascript`、`/bin/ps`、`sysctl`/`proc_pidpath`、`/usr/sbin/lsof`）與 Linux（`tmux`、`/proc`） |

### 測試接點

| 要控制的條件 | 接點或替代介面 | 正式環境限制 |
|---|---|---|
| 外部命令呼叫（`tmux`、`osascript`、`ps`、`lsof`） | `CommandRunner` trait 注入 | 正式環境使用 `std::process::Command` |
| Linux `/proc` 檔案系統讀取 | 可注入 `proc_root: PathBuf`（正式預設 `/proc`） | 離線測試指向 `TempDir` 合成 `/proc` 樹 |
