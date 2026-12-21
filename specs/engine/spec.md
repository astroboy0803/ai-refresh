# Engine 核心協作規格

## 摘要

定義 `ai-refresh` 核心編排引擎（`src/engine.rs`、`src/engine/scan.rs`、`src/engine/update.rs`）的完整行為：單實例鎖（`AI_REFRESH_LOCK`）、受控並行唯讀盤點與總盤點逾時、多宿主探索與去重、呼叫者排除、父 shell 擁有權驗證、按需批次更新與 `--reload` 同版續接、`--wait` 安全等待、二次複核、原位重啟、重啟後驗證與失敗復原。

## 職責與邊界

本目標負責：

- 依運作模式（`status`、`dry_run`、`refresh`、`refresh_wait`）編排 `host`、`tool` 與 `tools::file_lock` 協作。
- 強制落實全部安全硬規則：排除呼叫者、非 `Idle` 不動、版本未變更不動、缺少明確對話 ID 或 `cwd` 不動。
- 實作 `--wait` 有界輪詢等待（僅等待 `Busy`，絕不等待 `AwaitingApproval`／`Unknown`）。
- 執行重啟前快照、即時二次複核、原位重啟、重啟後驗證與失敗復原，產出完整的 `RefreshReport`。

本目標不負責：

- 直接呼叫外部命令或解析特定終端機輸出格式（由 `host` 與 `tool` 負責）。
- 參數解析與終端機文字排版（由 `cli` 負責）。

## 使用情境

| 使用者或呼叫端 | 使用時機 | 要完成的結果 |
|---|---|---|
| `cli` 模組 | 收到使用者請求 | 執行對應模式並回傳結構化 `RefreshReport` |

## 依賴與前置條件

| 依賴或條件 | 用途 | 無法使用時的結果 |
|---|---|---|
| `TerminalHost` / `ProcessInspector`（[specs/host/spec.md](../host/spec.md)） | 探索終端機與行程、擷取畫面、送出輸入 | 若某一宿主（如 `iTerm2`）不可用或無權限，記錄 `warnings` 並繼續處理其他可用宿主；全部宿主皆不可用時回報錯誤 |
| `ToolAdapter`（[specs/tool/spec.md](../tool/spec.md)） | 版本查驗、更新、狀態分類、對話 ID 解析、命令重建與退出序列 | 依工具別獨立處理，單一工具更新失敗不中斷其他工具之盤點與已更新工具之處理 |
| `tools::file_lock`（[specs/tools/file_lock/spec.md](../tools/file_lock/spec.md)） | 防止多個 `ai-refresh` 實例同時重啟同一組終端機 | 鎖衝突立即回傳 `EngineError::LockBusy` |

## 引用方式

| 項目 | 內容 |
|---|---|
| 封裝形式 | Rust 模組 `ai_refresh::engine` |
| 加入方式 | `src/lib.rs` 匯出 `pub mod engine;` |
| 引用方式 | 由 `cli` 建立 `RefreshEngine` 並呼叫 `execute(&self, request: RefreshRequest)`；用法範例見 [examples.md](examples.md) |

## 公開介面

### 公開項目摘要

| 名稱 | 類型 | 用途 | 對應規格 | 必要內部流程 |
|---|---|---|---|---|
| `RefreshEngine::execute` | 公開方法 | 執行盤點、預演或更新重啟完整流程 | `ENG-01` 至 `ENG-07` | 「安全重啟交易流程」 |

### `RefreshEngine::execute(&self, request: RefreshRequest) -> Result<RefreshReport, EngineError>`

依 `request.mode` 與 `request.target_tools` 執行唯讀盤點、預演或受控原位重啟，回傳完整 `RefreshReport`。

對應規格：

- `ENG-01`、`ENG-02`、`ENG-03`、`ENG-04`、`ENG-05`、`ENG-06`、`ENG-07`
- 必要內部流程：「安全重啟交易流程」

#### 輸入

| 名稱 | 型別 | 必要性 | 預設值 | 限制與說明 |
|---|---|---|---|---|
| `request` | `RefreshRequest` | 必要 | 無 | 包含 `mode`、`target_tools`、`wait_timeout`、`protect_pane` |

#### 輸出

| 型別或結果 | 說明 |
|---|---|
| `Result<RefreshReport, EngineError>` | 成功時回傳完整 `RefreshReport`（含逐項成功、略過與失敗結果）；鎖衝突或致命錯誤回傳 `EngineError` |

#### 失敗

| 情境 | 穩定錯誤或結果 |
|---|---|
| 無法取得單實例鎖 | `EngineError::LockBusy` |
| 系統級 I/O 或所有宿主偵測皆發生致命錯誤 | `EngineError::HostFatal` |

## 行為規格

### 公開行為

#### ENG-01：多宿主探索、去重與呼叫者排除

適用條件：

- 所有模式（`status`、`dry_run`、`refresh`、`refresh_wait`）。

輸入或觸發：

- `RefreshEngine::execute`。

行為規則：

- 探索所有可用宿主（`tmux` 與 macOS 直連 `iTerm2`）。
- 凡 `iTerm2` session 內正在執行 `tmux` client 者，必須由 `iTerm2` 結果中排除，避免與 `tmux` pane 重複。
- 僅保留符合 `request.target_tools` 之實例。
- **每輪盤點效能控制與正式操作前重新查證（v0.2.0）**：
  - 盤點階段共用單次每輪 `ps` 行程表快照，僅對目標工具（`codex`、`claude`、`agy`）與必要父／子行程執行深層屬性查詢（如 `lsof`/`sysctl`/`proc_pidpath`），並對可並行之唯讀查詢施加受控並行上限，目標將 macOS 盤點耗時由 23.565s 改善至 1–3s（以實測為準）。
  - 任何寫入模式（`refresh`、`refresh_wait`、`--reload`）在送出 `/exit`、`/restart` 或續接指令前，**必須捨棄盤點快取並即時重新查證**最新行程、父 shell、終端機綁定與畫面狀態。
- **macOS 舊執行檔被替換之未確認候選處理（v0.2.0）**：
  - 若 `host` 在 macOS 因舊執行檔已被替換而從可信前景行程與 TTY 資料補列未確認候選實例（缺少可信 `exe_path` 或路徑已失效），`--status` 須如實呈現該實例與未確認狀態，避免漏列。
  - 進入 `--dry-run`、`refresh`、`refresh_wait` 或 `--reload` 時，**嚴禁僅憑行程名稱或 `pane_current_command` 放行更新或原位重啟**；未通過可信實體執行檔與同源路徑檢核者一律標記 `SkipReason::Unsupported` 且零送鍵。
- **`--status --timeout` 總盤點逾時保護（預設 30 秒）**：
  - 於 `--status` 模式執行總盤點逾時監控（預設 30 秒，可由 `--timeout <secs>` 覆寫）。
  - 若逾時發生：保留已完成確認的部分盤點結果，於 `warnings` 記錄逾時摘要，所有尚未完成確認的終端機節點或實例一律安全跳過（不得推測為 `Idle` 或可重啟）。
- 透過呼叫者識別（PID 祖先鏈、`$TMUX_PANE`、`$ITERM_SESSION_ID`、呼叫者 TTY）標記呼叫者自身，處置固定為 `SkipCaller`。
- 若提供 `request.protect_pane`（格式 `%NUMBER`），於盤點結果中尋找唯一匹配的 `HostKind::Tmux` 實例並設為 `caller = true`；找不到或匹配多於一筆時，拒絕執行並回傳 `EngineError::HostFatal("protected AI pane missing or ambiguous")`。
- 若 `updater.requires_caller()` 為真且盤點結果無任何呼叫者命中（例如從脫離終端機的代理呼叫）：
  - 寫入模式（`refresh`、`refresh_wait`）直接拒絕執行並回傳 `EngineError::HostFatal("caller unresolved; specify --protect-pane %NUMBER")`，零更新、零送鍵。
  - 唯讀／預演模式（`status`、`dry_run`）將該提示收入 `warnings` 並繼續完成報告。

輸出與副作用：

- 產出已去重、依穩定鍵排序之候選實例清單；無任何外部寫入副作用。

失敗或禁止行為：

- 禁止將呼叫者自身列入重啟名單。
- 禁止對同一實體終端機同時以 `tmux` 與 `iTerm2` 執行兩次操作。

#### ENG-02：唯讀盤點（`status`）與預演（`dry_run`）

適用條件：

- `request.mode` 為 `status` 或 `dry_run`。

輸入或觸發：

- `RefreshEngine::execute`。

行為規則：

- 不取得寫入鎖（或採唯讀不鎖定）、不呼叫工具更新、不傳送任何鍵盤輸入或行程訊號。
- 對每個目標工具查詢目前系統安裝版本與執行檔 realpath。
- 對每個偵測實例評估其目前執行版本／binary 是否與已安裝版本不同、目前安全狀態（`Idle`／`Busy`／`AwaitingApproval`／`Unknown`）與明確對話 ID 解析結果。
- `dry_run` 模式額外為每個實例標註「若執行正式更新後之預計處置」（例如 `WouldRestart`、`SkipCaller`、`SkipUpToDate`、`SkipNotIdle`、`SkipMissingConversationId`）。

輸出與副作用：

- 回傳完整 `RefreshReport`；零外部副作用。

失敗或禁止行為：

- 嚴禁在 `status` 或 `dry_run` 中執行更新命令、送出按鍵或終止行程。

#### ENG-03：批次版本更新與版本變更判定

適用條件：

- `request.mode` 為 `refresh` 或 `refresh_wait`。

輸入或觸發：

- `RefreshEngine::execute` 取得單實例鎖後。

行為規則：

- 對每個目標工具記錄更新前已安裝版本與執行檔 realpath。
- 僅當該工具存在至少一個通過前置資格檢核（非呼叫者、具明確對話 ID 與有效 `cwd`、合法父 shell 擁有權、狀態為 `Idle` 或於 `--wait` 內轉為 `Idle`）且所有候選實例均仍在執行目前系統已安裝版本時，才呼叫 `UpdateExecutor::update` 執行升級；若本機已先行升級為同源 Homebrew Cask 較新版（同 prefix、同 cask 名、同相對路徑、版本遞增），且候選實例仍在跑同源舊版（`cask_catchup`），則跳過重複系統更新，直接以已安裝同源新版執行受控原位重啟追齊版本。
- 更新後重新查詢目前安裝版本與執行檔 realpath，並核對同源性（`same_source`）、版本未降級（`new >= old`）與穩定執行檔路徑未變。
- 判定實例「版本是否變更」之規則：
  - 若實例執行中版本字串已知且與更新後已安裝版本不同 → **版本已變更**。
  - 若實例執行中 binary realpath／inode 與更新後已安裝 binary realpath／inode 不同（例如原執行檔已被刪除或指向舊版本目錄）且可確認新安裝版本有效 → **版本已變更**。
  - 若兩者完全相同 → **版本未變更**（標記 `SkipUpToDate`）。
  - 若無法確認版本差異（例如安裝偵測失敗或更新失敗） → 保守標記略過，不重啟。
- 若某工具更新指令回傳失敗：記錄該工具更新失敗，且**不得**重啟該工具之任何實例。

輸出與副作用：

- 系統上已安裝之目標工具升級至最新版本（若更新可用）。

失敗或禁止行為：

- 版本未變更之實例嚴禁重啟。
- 工具更新失敗時嚴禁重啟該工具實例。

#### ENG-04：保守狀態把關與 `--wait` 有界等待

適用條件：

- 候選實例符合「非呼叫者」AND「版本已變更」AND「具備明確對話 ID 與有效 `cwd`」。

輸入或觸發：

- 進入單一實例重啟資格判斷。

行為規則：

- 呼叫 `ToolAdapter::classify_state` 判定狀態：
  - `Idle`：符合重啟資格。
  - `AwaitingApproval`：立即標記 `SkipNotIdle(AwaitingApproval)`，**絕不等待、絕不觸碰**。
  - `Unknown`：立即標記 `SkipNotIdle(Unknown)`，**絕不等待、絕不觸碰**。
  - `Busy`：
    - 若未啟用 `--wait`：立即標記 `SkipNotIdle(Busy)`，絕不觸碰。
    - 若啟用 `--wait`：以固定輪詢間隔（例如每 2 秒，可透過測試接點控制）重查行程與畫面，最長等待 `request.wait_timeout`：
      - 轉為 `Idle` → 通過等待，進入 `ENG-05`。
      - 轉為 `AwaitingApproval` 或 `Unknown` → 立即停止等待並標記對應 `SkipNotIdle`，絕不觸碰。
      - 實例行程已自行結束 → 停止等待並標記 `SkipExited`。
      - 逾時仍為 `Busy` → 標記 `SkipWaitTimeout`，絕不觸碰。

輸出與副作用：

- 僅在等待期間執行唯讀查詢。

失敗或禁止行為：

- 禁止對 `Busy`、`AwaitingApproval` 或 `Unknown` 實例送出任何輸入或訊號。

#### ENG-05：即時二次複核與原位優雅重啟

適用條件：

- 實例已通過 `ENG-01`、`ENG-03`、`ENG-04` 全部資格檢核。

輸入或觸發：

- 進入單一實例重啟階段。

行為規則：

- 建立 `RestartSnapshot`：保存原 PID、原執行檔路徑與版本、原 `cwd`、原 `argv`、明確對話 ID、重建後的完整續接命令（`cd -- <escaped_cwd> && <tool_resume_cmd>`）。
- **二次複核（Double-Check）**：在更新完成後、送出第一個退出或重啟按鍵前，重新核對終端機綁定（`host.bound`）、安裝一致性、呼叫者狀態、PID／`argv`／`cwd`／`exe`／`loaded_version`、安全狀態仍為 `Idle`（若更新期間使用者已輸入草稿轉為 `Unknown` 或觸發授權提示轉為 `AwaitingApproval`，立即中止並略過，絕不送出任何按鍵）。
- **Claude 優先原位 `/restart` 分支（依 `TL-07`）**：
  - 僅限 `Claude`（`Codex` 與 `Agy` 未查到同等官方命令，固定走下方既有 `/exit` + 明確 ID 策略）。
  - 當更新後二次複核確認為 `Idle` 且官方 footer 明示 `/restart`（或別名 `/update`）可用時，優先直接送出 `/restart`（不發送 `/exit`），接著進入 `ENG-06` 驗證新版本與同一對話。
  - 若官方 footer 未明示 `/restart` 可用（明確不支援）：若具備合法父 shell 擁有權、有效 `cwd`、明確對話 ID 與安全白名單參數，回退至下方既有策略（`/exit` + `claude --resume <id>`）；若支援狀態或必要安全條件不明（例如缺明確對話 ID 或畫面不明），一律保守略過不動（零送鍵）。
- **既有原位重啟策略（`Codex`、`Agy`，以及未支援 `/restart` 的 `Claude`）**：
  - 確認直接父行程為合法互動 shell（`/bin/bash`、`/bin/zsh`、`/bin/sh`、`/usr/bin/bash`、`/usr/bin/zsh`）。
  - **優雅退出**：透過 `TerminalHost::deliver(..., "/exit", true)` 送出退出指令，在 15 秒逾時內等待原 PID 結束且原父 shell 重回唯一前景且無子行程（再靜默複核 250ms）。
    - 若逾時仍未退出或交接給未知 shell：**禁止發送 `SIGKILL`**，記錄失敗原因並回報 `FailedExitTimeout`。
  - **原位重啟**：確認原 PID 已結束後，於同一 pane／session 送出 `cd -- <escaped_cwd> && <tool_resume_cmd>` 與換行。

輸出與副作用：

- 原終端機 pane／session 內優雅結束舊版工具並原地啟動新版工具續接原明確對話 ID。

失敗或禁止行為：

- 禁止在未通過二次複核時送出按鍵。
- 禁止使用 `--continue` 或 `--last` 取代明確對話 ID。
- 禁止關閉、殺掉或重建原 pane／視窗／分頁。

#### ENG-08：`--reload` 主動同版原位重啟續接（不執行升級）

適用條件：

- 使用者指定 `--reload`（可搭配 `--dry-run`、`--wait`、`--wait-timeout`、`--protect-pane`）。

輸入或觸發：

- `RefreshEngine::execute` 收到 `reload = true` 之 `RefreshRequest`。

行為規則：

- **禁止執行升級**：全程不呼叫 `updater.update(tool)`（更新呼叫次數固定為 `0`），不執行任何 `brew upgrade` 或 `<tool> update`。
- **同版允許續接**：不因「執行中版本 == 磁碟安裝版本」而標記 `SkipReason::UpToDate`；凡通過全部前置安全檢核的實例，於 `--dry-run --reload` 標記 `WouldRestart`，於正式 `--reload`（含 `--reload --wait`）進入二次複核、原位重啟與重啟後驗證（`ENG-05`、`ENG-06`、`ENG-07`）。
- **完整保留安全硬規則**：
  - 排除呼叫者自身（含脫離終端機未指定 `--protect-pane %NUMBER` 時拒絕正式 `--reload`）；
  - 要求明確對話 ID（或經驗證之 `Claude` 官方 `/restart` 條件／PID 證據，禁止 `--last`／`--continue`）；
  - 草稿保護（`Unknown` 不動）、忙碌保護（未帶 `--wait` 不動；待授權絕不等待也不動）；
  - 送鍵前即時重新查證最新行程、父 shell、終端機綁定與畫面仍為 `Idle`。
- **邊界與禁止行為**：
  - **無法保證帳號切換成功**：`--reload` 僅保證安全原位重啟並續接原明確對話，不驗證亦不保證目標 CLI 內部登入帳號已切換成功。
  - **禁止自動跨帳號送出提示**：絕不為了測試登入狀態或跨帳號驗證而自動送出任何 prompt 或對話文字。

輸出與副作用：

- `--dry-run --reload`：零取鎖、零更新、零送鍵，回報預計重啟清單。
- 正式 `--reload`：取單實例鎖、零工具升級、僅對確認安全閒置實例執行原位重啟續接與驗證。

失敗或禁止行為：

- 禁止在 `--reload` 模式下觸發任何套件升級。
- 禁止自動送出測試 prompt 驗證帳號切換。

#### ENG-06：重啟後驗證

適用條件：

- `ENG-05` 已送出原位重啟指令。

輸入或觸發：

- 原位重啟指令送出後。

行為規則：

- 在驗證逾時窗口（預設 20 秒）內輪詢該 pane／session：
  1. 確認出現目標工具的新主行程，且 `new_pid != old_pid`。
  2. 確認新行程的執行檔 realpath／版本符合更新後的目標版本，且仍屬同一對話（明確對話 ID 一致，未開新對話或串話）。
  3. 經過短暫穩定觀察窗（預設 2 秒）後，確認 `new_pid` 仍存活且未立即崩潰退回 shell（畫面非空）。
  4. 檢查畫面輸出不含致命啟動／續接錯誤特徵（如 `session not found`、`unknown option`、`invalid conversation` 等）。
- 四項全數通過才標記為 `RestartedVerified`。
- 若係經由 `Claude` 官方 `/restart` 路徑送出而驗證失敗或逾時：**禁止二次送出 `/exit`、禁止 `SIGKILL`、禁止觸發二次重啟**，直接保留終端機現場、標記 `FailedVerification`（結束碼 `12`）並輸出診斷與手動復原指令（`manual_recovery_command`）。

輸出與副作用：

- 更新 `InstanceOutcome` 之驗證結果。

失敗或禁止行為：

- 不得以「已送出指令」直接宣告成功；未通過四項驗證者一律進入 `ENG-07` 失敗復原。

#### ENG-07：失敗復原與人工指引

適用條件：

- `ENG-05` 重啟啟動失敗或 `ENG-06` 驗證失敗。

輸入或觸發：

- 驗證失敗或新行程異常退出。

行為規則：

- 擷取脫敏診斷摘要（不含真實對話內容或憑證）。
- **Claude `/restart` 失敗禁止二次退出**：若本次係採用 `Claude` 官方 `/restart` 路徑且驗證失敗或逾時，**絕不再送出 `/exit` 或嘗試以 `/exit` 強制接管重啟**；僅保留現場、標記 `FailedVerification` 並輸出脫敏診斷與手動復原指令。
- 檢查該 pane／session 目前狀態（僅適用於既有 `/exit` + `--resume` 路徑）：
  - 若新行程已退出回 shell，且 `RestartSnapshot` 記錄的原版執行檔路徑仍存在於磁碟且可執行：
    - 嘗試**最多一次**安全復原：在原 pane 送出 `cd -- <escaped_cwd> && <old_binary_resume_cmd>`，並驗證原版行程是否成功啟動存活。
    - 若復原成功，標記 `RecoveredToPreviousVersion`（仍視為異常事件，報告中清楚記錄新版失敗原因與已復原版本）。
    - 若復原失敗，標記 `FailedVerification` 並停止重試。
  - 若原版執行檔已不存在於磁碟（例如原地覆寫升級），或新行程仍卡住未退回 shell：
    - 不強行殺行程、不關閉 pane，標記 `FailedVerification`。
- 無論是否自動復原成功，皆須在 `InstanceOutcome` 中提供明確、可直接複製貼上的 `manual_recovery_command`（含 `cd -- <escaped_cwd>` 與明確對話 ID）。

輸出與副作用：

- 保留原終端機環境完整，產出可追蹤的失敗／復原紀錄。

失敗或禁止行為：

- 禁止無限重試復原。
- 禁止關閉或銷毀原 pane／視窗／分頁。

### 共同行為保證

#### 單一實例故障隔離

適用公開行為：

- `ENG-03`、`ENG-05`、`ENG-06`、`ENG-07`

保證：

- 單一實例的重啟或驗證失敗不得中止其餘已確認安全實例的處理（除非發生單實例鎖異常等全域致命錯誤）；所有實例最終皆須出現在 `RefreshReport` 中。

## 錯誤與失敗行為

| 情境 | 穩定錯誤或結果 | 必要資料 | 副作用與禁止行為 |
|---|---|---|---|
| 鎖衝突 | `EngineError::LockBusy` | 鎖路徑 | 不觸碰任何工具或終端機 |
| 單一宿主（如 `iTerm2`）不可用 | 寫入 `report.warnings`，繼續其餘宿主 | 錯誤摘要 | 不中斷 `tmux` 盤點 |
| 優雅退出逾時 | 標記該實例 `FailedExitTimeout` | 原 PID 與脫敏畫面尾部 | 禁止 `SIGKILL`，不繼續送出重啟指令 |
| 重啟後驗證失敗 | 進入 `ENG-07` 復原流程 | 失敗原因與手動復原指令 | 不關閉 pane，最多一次自動復原 |

## 實作設計

### 實作位置與執行平台

| 項目 | 內容 |
|---|---|
| 程式位置 | `src/engine.rs`、`src/engine/scan.rs`、`src/engine/update.rs` |
| 執行平台與必要能力 | Rust（2021 edition）；macOS 與 Linux |

### 必要內部流程與設計約束

#### 安全重啟交易流程

使用於公開入口：

- `RefreshEngine::execute`

落實規格：

- `ENG-04`、`ENG-05`、`ENG-06`、`ENG-07`

必須固定的理由：

- 顛倒「快照 → 二次複核 → 優雅退出 → 確認退出 → 原位啟動 → 驗證 → 失敗復原」順序將導致競態覆蓋忙碌對話、遺失復原資訊或誤判成功。

```text
snapshot = build_restart_snapshot(instance)
recheck = inspect_and_classify(instance.host_target)
if recheck.pid != snapshot.old_pid or recheck.state != Idle or recheck.is_caller:
    return Skip(recheck.reason)

send_graceful_exit(instance.host_target, tool.graceful_exit_sequence())
if not wait_until_pid_exits(snapshot.old_pid, exit_timeout):
    return FailedExitTimeout(snapshot.manual_recovery_command)

send_command(instance.host_target, snapshot.relaunch_command)
verify = verify_relaunch(instance.host_target, snapshot, target_version, verify_timeout, settle_window)
if verify.ok:
    return RestartedVerified(verify.new_pid, verify.new_version)

return attempt_recovery_or_report(instance.host_target, snapshot, verify.error)
```

### 測試接點

| 要控制的條件 | 接點或替代介面 | 正式環境限制 |
|---|---|---|
| 時間推進與輪詢逾時 | `Clock` trait（`now()`、`sleep()`） | 正式環境使用 `Instant::now` 與 `thread::sleep`，不改變公開契約 |
| 宿主、行程與更新命令 | `TerminalHost`、`ProcessInspector`、`ToolAdapter` trait 注入 | 正式環境注入真實實作，測試環境使用 100% 離線假實作 |
