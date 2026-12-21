# 端到端協作流程測試規格

## 驗收原則

- 遵循 [SDD 規範](../../../standards/sdd/standard.md#開發與測試) 與 [專案測試要求](../../../standards/project/testing.md)。
- 預設整合測試放於 `tests/`，使用假宿主／假工具與 `tests/fixtures/` 的合成資料，100% 離線執行。
- 顯式實機測試一律標示 `#[ignore]`，嚴禁觸碰使用者真實日常對話；執行前須取得使用者當次明示授權。
- 任何實機盤點輸出、隔離測試紀錄與合成資料均不得包含使用者真實對話內容、完整終端機捲動輸出、API Key／OAuth Token、私人對話 ID 或個人本機敏感路徑。

## 測試範圍：CLI → Engine → Host → Tool 完整協作

### E2E-T01：離線多宿主混合場景完整批次更新與重啟

對應規格：[specs/cli/spec.md](../../cli/spec.md)、[specs/engine/spec.md](../../engine/spec.md)、[specs/host/spec.md](../../host/spec.md)、[specs/tool/spec.md](../../tool/spec.md)

測試目標：

驗證完整管線同時處理 `tmux` 與 macOS 直連 `iTerm2`、排除呼叫者與內嵌 `tmux` client、略過 `Busy`/`AwaitingApproval`/`Unknown`/缺對話 ID 實例、僅重啟確認 `Idle` 且版本變更者，並回傳正確 JSON 報告與語意結束碼 `10`（部分略過）。

#### Given

- 合成環境含 6 個終端機節點：呼叫者 `tmux` pane、內嵌 `tmux` 的 `iTerm2` session、直連 `iTerm2` 閒置舊版 `claude`（具明確 `--resume` ID）、`tmux` 閒置舊版 `codex`（具明確 `resume` ID）、`tmux` 待授權 `agy`、`tmux` 無明確 ID 的 `codex`。

#### When

- 經由 `cli::run_with_args` 執行 `ai-refresh --format json`。

#### Then

- 僅 2 個確認閒置且具明確 ID 的實例執行原位重啟並標記 `RestartedVerified`。
- 呼叫者、待授權、無明確 ID 皆未收到任何送鍵；內嵌 `tmux` 的 `iTerm2` session 已去重。
- 結束碼為 `10`（有安全略過項目），JSON 報告計數一致。

### E2E-T02：單實例鎖衝突（`LOCK_BUSY`）

對應規格：[specs/cli/spec.md](../../cli/spec.md) `CLI-03`、[specs/tools/file_lock/spec.md](../../tools/file_lock/spec.md)

測試目標：

確認當另一進程已持有暫存目錄內之單實例鎖時，正式執行立即回傳結束碼 `15` 且零工具更新。

#### Given

- 於 `TempDir` 預先持有 `ai-refresh.lock` 獨佔鎖。

#### When

- 以該鎖路徑執行 `ai-refresh`。

#### Then

- 立即回傳結束碼 `15`，`stderr` 含 `LOCK_BUSY`，零外部操作。

### E2E-T03（顯式／第一階段）：macOS 唯讀實機盤點（`--status`／`--dry-run`）

對應規格：[specs/cli/spec.md](../../cli/spec.md) `CLI-01`、`CLI-02`、`CLI-03`、[specs/engine/spec.md](../../engine/spec.md) `ENG-01`、`ENG-02`、[specs/host/spec.md](../../host/spec.md) `HST-01`、`HST-02`、`HST-03`、`HST-04`、[specs/tool/spec.md](../../tool/spec.md) `TL-01`、`TL-03`、`TL-04`

測試目標：

於 macOS 實機環境（真實 `tmux` 與直連 `iTerm2`）執行純唯讀盤點與非破壞性預演，確認三種工具（`codex`、`claude`、`agy`）的版本與安裝來源偵測、內嵌 `tmux` 去重、呼叫者自身排除、未指定對話 ID 與非 `Idle` 狀態保守分類，以及全程零取鎖、零更新、零送鍵與無私人資訊外洩。

#### Given

- 使用者當次明示授權執行第一階段唯讀實機盤點。
- 已以 `cargo build --release --locked --offline --bin ai-refresh` 建置可執行檔，於 macOS 本機終端機（`tmux` pane 或直連 `iTerm2` session）中執行。

#### When

- 依序執行純唯讀與預演指令：`ai-refresh --status`、`ai-refresh --status --format json`、`ai-refresh --dry-run`（可視需要搭配單工具 `codex`、`claude`、`agy` 篩選）。

#### Then

- **零副作用**：不建立或佔用單實例鎖、不呼叫任何套件管理員或工具更新指令、不對任何真實對話送出輸入或訊號；結束碼為 `0`。
- **三工具盤點**：`tools` 區段正確回報 `codex`、`claude`、`agy` 的已安裝版本與路徑（未安裝者安全略過，未驗證來源標示降級）。
- **排除自身與脫離終端機保護**：若執行 `ai-refresh` 所在的終端機本身命中受管實例，必標記 `Skipped(Caller)`；若由脫離終端機的代理呼叫致自動辨識為 `caller=0`，唯讀／預演模式於 `warnings` 提示須指定 `--protect-pane %NUMBER`，正式更新模式則拒絕執行（結束碼 `1`）。
- **宿主去重與降級**：附掛於 `iTerm2` 的 `tmux` client session 已自動去重交由 `tmux` 管理；若 `iTerm2` 未執行或缺少 Automation 權限，僅輸出脫敏 `warnings` 且不中斷 `tmux` 盤點。
- **保守分類與未指定 ID**：
  - 未帶明確對話 ID（或使用 `--last`/`--continue`）的實例標記 `Skipped(MissingConversationId)`。
  - 提示列含草稿或未辨識版面判為 `Unknown`、授權／信任確認畫面判為 `AwaitingApproval`、執行中或有活躍子行程判為 `Busy`，於 `--dry-run` 皆顯示對應安全略過原因。
  - **保守誤判限制**：畫面若於歷史輸出／捲動內容出現授權關鍵字，fail-closed 規則可能將非待授權畫面歸類為 `AwaitingApproval`；此結果不應視為實際待授權數量，僅代表保守不動。
  - 若本機已先裝妥同源 Homebrew Cask 較新版而實例仍在執行同源舊版，確認能辨識版本落差並於 `--dry-run` 判定可追齊（`WouldRestart`）或顯示對應略過原因。
- **資料保護**：留存或回報結果時僅保留去識別化摘要（狀態、計數、工具別與處置類別），移除或遮蔽私人路徑、真實對話 ID 與終端機內容。

### E2E-T04（顯式／第二階段）：macOS 隔離 `tmux` 與隔離 `iTerm2` 受控驗收

對應規格：[specs/engine/spec.md](../../engine/spec.md) `ENG-01` 至 `ENG-07`、[specs/host/spec.md](../../host/spec.md) `HST-01`、`HST-02`、`HST-04`、`HST-05`、[specs/tool/spec.md](../../tool/spec.md) `TL-02` 至 `TL-06`

測試目標：

於完全隔離的獨立 `tmux` socket（`tmux -S <tmp>/test.sock -f /dev/null`）與隔離 `iTerm2` 測試視窗（僅針對測試建立的單一 session ID 運作並於結束時自動關閉），搭配合成終端機測試程式（`tests/fixtures/terminal.rs`），實機驗證真實終端機畫面擷取、按鍵送出、父 shell 擁有權、原子 TTY 核對與全套安全／異常矩陣，絕不觸碰預設 `tmux` server 或使用者真實日常對話。

#### Given

- 使用者當次明示授權執行第二階段隔離終端機驗收，且 macOS 已允許測試終端機對 `iTerm2` 執行 Automation（執行隔離 `iTerm2` 情境時）。
- 於 `/private/tmp` 建立隔離暫存目錄，以 `tests/fixtures/terminal.rs` 編譯出合成工具執行檔（分置於 `old/` `1.0.0` 與 `new/` `2.0.0`），並於獨立 `tmux` socket 或隔離 `iTerm2` 測試視窗內以互動 `/bin/bash -i` 啟動受控情境。
- 單實例鎖路徑透過 `AI_REFRESH_LOCK` 指向該隔離暫存目錄，不與日常鎖檔共用。

#### When

- 以 `RefreshEngine::with_dependencies`（注入受限於隔離 socket／單一測試 session ID 的 `TmuxHost`／`Iterm2Host`、真實 `ProcInspector::system()` 與受控 `UpdateExecutor`）逐項執行以下驗收情境：
  1. **三工具原位重啟與續接驗證（隔離 `tmux`）**：分別以 `codex resume fixture`、`claude --resume=fixture`、`agy --conversation=fixture` 執行正式更新與重啟。
  2. **隔離 `iTerm2` 原位重啟與續接驗證**：於隔離 `iTerm2` 測試視窗啟動受控實例並執行正式更新與重啟，驗證 `osascript` 查詢、畫面讀取與原子 TTY 寫入。
  3. **未指定對話 ID**：以無明確對話 ID（直接啟動或僅帶 `--last`/`--continue`）執行工具並觸發更新流程。
  4. **排除自身（呼叫者）**：將目標隔離終端機設為命中呼叫者識別特徵（如 `$TMUX_PANE`／`$ITERM_SESSION_ID`／PID 祖先鏈／TTY）並觸發更新流程。
  5. **等待忙碌轉閒置（`--wait`）**：工具先輸出忙碌畫面，於背景數秒後清除並切換為已知閒置提示符，以 `RunMode::RefreshWait` 執行（並驗證逾時仍忙碌時安全略過）。
  6. **草稿保護**：工具於提示列輸出未送出草稿（如 `› draft`）並觸發更新流程。
  7. **授權保護**：工具輸出授權確認提示（如 `Allow this command?` 併同提示符）並觸發更新流程（含 `--wait` 情境下確認不等待）。
  8. **更新失敗**：受控更新器於執行 `update()` 時回傳失敗，驗證引擎處置與對應結束碼。
  9. **驗證失敗與單次復原**：更新後新版執行檔（`2.0.0`）啟動即退出，退回原互動 shell，驗證單次自動復原至舊版（`1.0.0`）與手動復原指令輸出。
  10. **已升級舊程序追齊**：執行前符號連結已指向新版（`2.0.0`），但隔離終端機內行程仍執行舊版（`1.0.0`），觸發正式更新流程。

#### Then

- **情境 1、2（三工具與隔離 `iTerm2` 續接驗證）**：原行程收到 `/exit` 優雅退出，原位送出 `cd -- <cwd> && <resume_cmd>` 後啟動新版行程（新 PID != 舊 PID、父行程為原互動 shell、版本升為 `2.0.0`、明確 ID 與 `cwd` 一致、穩定存活且畫面非空），結果標記 `RestartedVerified`。
- **情境 3（未指定 ID）**：標記 `Skipped(MissingConversationId)`，不呼叫更新、零送鍵、原行程維持舊版未退出。
- **情境 4（排除自身）**：標記 `Skipped(Caller)`，不呼叫更新、零送鍵、原行程維持舊版未退出。
- **情境 5（等待）**：等待 `Busy` 轉為 `Idle` 後完成原位重啟並標記 `RestartedVerified`（逾時情境則標記 `Skipped(WaitTimeout)` 且零送鍵）。
- **情境 6（草稿）**：標記 `Skipped(NotIdle(Unknown))`，不呼叫更新、零送鍵、原行程維持 `old/` 版本未退出。
- **情境 7（授權）**：標記 `Skipped(NotIdle(AwaitingApproval))`，絕不等待、不呼叫更新、零送鍵、原行程維持 `old/` 版本未退出。
- **情境 8（更新失敗）**：標記 `Skipped(ToolUpdateFailed)`，該工具實例零送鍵、原行程未退出（對應 CLI 語意結束碼 `11`）。
- **情境 9（復原）**：不發送 `SIGKILL`、不關閉 pane／視窗，嘗試最多一次自動復原舊版並標記 `RecoveredToPreviousVersion` 且附 `manual_recovery_command`（若舊版不存在則標記 `FailedVerification` 並附手動復原指令，對應 CLI 語意結束碼 `12`）。
- **情境 10（已升級舊程序）**：不重複執行 `update()`（呼叫次數為 `0`），直接二次複核、優雅退出並原位續接至已安裝新版，標記 `RestartedVerified`。
- **隔離與清理**：測試結束（含失敗或 panic）時由 `Drop` 自動銷毀隔離 `tmux` server（`kill-server`）、關閉測試建立之單一 `iTerm2` session 並刪除暫存目錄；全程零影響預設 `tmux` server 與其他真實 `iTerm2` 視窗。

### E2E-T05（顯式／增量驗收）：三工具真實專用對話兩輪記憶續聊、自動 ID 辨識差異、窄窗狀態、呼叫者保護與終端清理（禁止升級）

對應規格：[specs/cli/spec.md](../../cli/spec.md) `CLI-01`、`CLI-03`、[specs/engine/spec.md](../../engine/spec.md) `ENG-01`、`ENG-02`、`ENG-05`、`ENG-06`、[specs/host/spec.md](../../host/spec.md) `HST-01`、`HST-02`、`HST-04`、`HST-05`、[specs/tool/spec.md](../../tool/spec.md) `TL-03`、`TL-04`、`TL-05`、`TL-06`

測試目標：

在**嚴禁執行任何工具／套件升級**與**嚴禁觸碰使用者真實日常對話**的前提下，使用三套已登入帳號（`codex`、`claude`、`agy`）之少量額度，於專用隔離終端機進行真實 CLI 專用對話兩輪記憶驗收，核對：
1. 真實明確 ID 退出與原位續聊之跨重啟記憶一致性；
2. 無明確 ID 直接啟動與帶明確 ID 啟動在自動 ID 辨識與 `ai-refresh` 處置上的差異；
3. 窄窗寬度下真實 TUI 畫面（折行／截斷）之保守狀態判定（`Idle` vs `Unknown`）；
4. 真實專用終端中之呼叫者保護（直接 pane 自動排除、脫離終端機拒絕操作、有效 `--protect-pane` 顯式排除）；
5. 驗收結束後專用終端、鎖檔與暫存目錄完全清理，且零記錄私密內容。

#### Given

- 使用者當次明示授權使用三套已登入帳號（`codex`、`claude`、`agy`）少量額度執行真實專用對話兩輪記憶驗收與專用終端清理，並明確禁止任何套件或工具升級（禁止執行 `brew upgrade`、`codex update`、`claude update`、`agy update`）。
- 於獨立隔離暫存目錄建立專用隔離 `tmux` server（`tmux -S <tmp>/live-mem.sock -f /dev/null`，絕不使用預設 `tmux` server）與隔離單實例鎖 `AI_REFRESH_LOCK`，必要時另建單一專用隔離 `iTerm2` 測試視窗；工作目錄為空白暫存目錄，不含任何私人檔案。
- 驗收前先記錄三工具磁碟版本（`--version`），供驗收後核對版本零變動。

#### When

1. **自動 ID 辨識差異核對（三工具）**：
   - 於專用隔離終端分別以「無明確 ID 直接啟動」（`codex`、`claude`、`agy`）建立一次專用對話並完成第一輪無敏感記號寫入（如一次性合成字串，例如 `MEM-PROBE-<nonce>`，要求回覆確認），觀察 `ai-refresh --status`／`--dry-run` 是否將無明確 ID 實例辨識為 `MissingConversationId`（並記錄實機能否取得或反查該對話 ID 之差異，確認程式不以 `--last`／`--continue` 猜測）。
2. **真實明確 ID 退出與兩輪記憶續聊（三工具）**：
   - 取得該專用對話之明確 ID，以明確續接命令（`codex resume <id>`、`claude --resume <id>`、`agy --conversation <id>`）於專用隔離終端啟動並確認盤點可正確萃取明確 ID。
   - 依原位安全重啟流程送出 `/exit` 優雅退出，確認原行程結束並回到原互動 shell，原位以 `cd -- <cwd> && <resume_cmd>` 重新續接原對話（全程不執行升級）。
   - 於續接後的新行程進行第二輪對話，詢問第一輪寫入的合成記號，確認回憶結果與原對話一致。
3. **窄窗狀態判讀（三工具）**：
   - 於專用隔離 `tmux` pane 調整至窄寬度（例如使提示列或狀態列 footer 發生折行或截斷，如寬度 50–60 欄），在三工具待機畫面下執行唯讀盤點（`--status`／`--dry-run`），觀察並記錄狀態分類結果（`Idle` 或保守降級為 `Unknown`）與原因。
4. **呼叫者保護（`caller`）**：
   - 核對三種呼叫情境：於專用隔離 `tmux` pane 內直接執行（自動命中 `Skipped(Caller)`）、於脫離終端機環境不帶 `--protect-pane` 執行正式寫入模式（拒絕執行，結束碼 `1`）、於脫離終端機環境帶有效 `--protect-pane %NUMBER`（對應專用 pane 標記 `Skipped(Caller)` 且零送鍵）。
5. **專用終端與環境清理**：
   - 驗收結束（無論成功、部分受限或失敗）後，正常退出專用對話、銷毀專用隔離 `tmux` server（`tmux -S <tmp>/live-mem.sock kill-server`）、關閉專用隔離 `iTerm2` 視窗（若有建立）、移除隔離暫存目錄與鎖檔，並核對無殘留測試行程。

#### Then

- **禁止升級保證**：全程未呼叫任何套件管理員或 CLI 升級指令，驗收前後 `codex`、`claude`、`agy` 磁碟版本與執行檔路徑完全一致。
- **真實明確 ID 兩輪記憶驗收**：每個受測工具（受限工具如實標註，不強行宣稱通過）皆能於 `/exit` 優雅退出並原位帶明確 ID 續接後，在第二輪正確回覆第一輪合成記號，證明續接至同一真實對話且記憶未遺失。
- **自動 ID 辨識差異**：明確記錄三工具「直接啟動（無明確 ID）」與「帶明確 ID 啟動」於 `ai-refresh` 盤點中的行為差異；直接啟動者維持保守略過（`Skipped(MissingConversationId)`），絕不以 `--last`／`--continue` 取代明確 ID。
- **窄窗狀態**：窄窗下若 footer／提示列無法完整匹配，系統須保守降級為 `Unknown`（fail-closed，零送鍵），不得誤判為不安全重啟；若工具在窄窗仍維持完整已知提示符則如實記錄實際判定結果。
- **呼叫者保護**：直接 pane 呼叫必排除自身（`Skipped(Caller)`）、脫離終端機未指定保護必拒絕正式操作（結束碼 `1`）、有效 `--protect-pane` 必保護目標 pane 且零送鍵。
- **徹底清理與資料保護**：專用隔離 `tmux` server、專用 `iTerm2` 視窗、暫存目錄與鎖檔皆已清除，使用者真實日常對話與預設 `tmux` server 零受影響；任何留存紀錄與最終文件僅保留去識別化結果，不保存真實對話全文、帳號資訊、私人對話 ID、完整捲動輸出或個人本機路徑。

### E2E-T06（顯式／規格新增，待實作與實測）：Claude 官方 footer `/restart` 優先原位重啟與回退驗收

對應規格：[specs/engine/spec.md](../../engine/spec.md) `ENG-05`、`ENG-06`、`ENG-07`、[specs/tool/spec.md](../../tool/spec.md) `TL-07`、[dependencies/claude-code.md](../../../dependencies/claude-code.md)

測試目標：

驗證 `Claude` 更新後於安全閒置狀態優先依官方 footer 明示採用 `/restart`（別名 `/update`），並核對未明示時回退既有 `/exit` + `claude --resume <id>`、不明時安全略過、送出後驗證同一對話與新版本、驗證失敗絕不二次送出 `/exit`，以及 `Codex`／`Agy` 維持既有策略。

#### Given

- 使用者當次明示授權執行隔離或受控端到端驗收；僅限原生 macOS／Linux（非 WSL）。
- 準備對照情境：(1) `Claude` 安全閒置且官方 footer 明示 `/restart`（或 `/update`）可用；(2) `Claude` 版本雖 `>= 2.1.288`（或一般文字出現 `/restart`）但官方 footer 未明示可用；(3) `Claude` 官方 footer 未明示且無明確 ID 或非閒置；(4) `Claude` `/restart` 送出後版本／對話驗證失敗；(5) `Codex` 與 `Agy` 閒置實例。

#### When

- 經由 `RefreshEngine` 執行更新後重啟交易流程（隔離替身或受控實機環境）。

#### Then

- 情境 1：優先送出 `/restart`（零 `/exit`），驗證新版本與同一對話後標記 `RestartedVerified`。
- 情境 2：不猜測 `/restart`，回退 `/exit` + `claude --resume <id>` 並完成四項驗證。
- 情境 3：保守略過，零送鍵。
- 情境 4：驗證失敗後**絕不二次送出 `/exit`**、不 `SIGKILL`、不關閉 pane，回報 `FailedVerification`（結束碼 `12`）與 `manual_recovery_command`。
- 情境 5：`Codex` 與 `Agy` 維持既有 `/exit` + 明確 ID 策略，絕不送出 `/restart`。

### E2E-T07（顯式／`v0.2.0` 發行版驗收）：macOS 盤點效能、互動進度、總逾時、繁中表格與 `--reload` 同版續接

對應規格：[specs/cli/spec.md](../../cli/spec.md) `CLI-01`、`CLI-02`、`CLI-03`、[specs/engine/spec.md](../../engine/spec.md) `ENG-01`、`ENG-08`、[specs/host/spec.md](../../host/spec.md) `HST-01`、`HST-03`

測試目標：

於 macOS 本機試用環境驗證 v0.2.0 核心體驗與效能改進：
1. 盤點總耗時由基線 `23.565s` 顯著改善至目標 `1–3s` 區間（以實測為準）；
2. 互動文字模式 `stderr` 立即顯示階段與經過秒數、阻塞時每秒刷新、退出清除，且 `--format json` 與 `--quiet` 零污染；
3. `--status --timeout 30` 逾時時保留部分結果、跳過未確認節點；
4. 預設繁中表格正確呈現 `tmux session:window.pane`、實際／安裝版本、狀態與摘要耗時，支援 `--verbose`/`--quiet` 且不破壞既有 JSON 格式；
5. macOS 舊執行檔已被替換時，盤點可從可信前景行程與 TTY 資料補列未確認候選（修正 `pane_current_command` 為三套工具 31 個但 `--status` 僅列 10 個之漏列問題），且嚴格禁止僅靠名稱放行重啟；
6. 窄窗寬度下維持保守狀態判定（折行／截斷判 `Unknown`）且進度列不殘留；
7. `--dry-run --reload` 與隔離終端 `--reload` 同版原位續接通過且零工具升級、保留全部安全閘門、零自動跨帳號送出提示。

#### Given

- 使用者當次明示授權執行 v0.2.0 本機唯讀盤點效能計時與隔離終端 `--reload` 驗收；嚴禁觸碰使用者真實日常對話、嚴禁升級工具、嚴禁操作 Homebrew。

#### When

1. 於本機環境執行 `ai-refresh --status`（分別測試互動 TTY 預設表格、`--verbose`、`--quiet`、`--format json` 與 `--status --timeout <secs>`）並量測盤點耗時。
2. 於本機環境執行唯讀 `ai-refresh --dry-run --reload` 確認同版預演結果與安全略過原因。
3. 於隔離 `tmux` socket 啟動與磁碟同版（如 `1.0.0 == 1.0.0`）之合成工具實例，執行 `--reload` 與 `--dry-run --reload`，同時核對呼叫者排除、無明確 ID、草稿、忙碌與二次複核行為。

#### Then

- **效能實測**：記錄實際 macOS 盤點耗時（對照基線 `23.565s` 與目標 `1–3s`，以實測數字為準）。
- **互動進度與輸出**：TTY `stderr` 即時顯示階段與秒數並於結束清除；`--format json` 輸出單一合法且向後相容 JSON；繁中表格含 `session:window.pane`、實際／安裝版本、狀態與摘要耗時。
- **未確認候選與安全防呆**：對照 `tmux` `pane_current_command` 總數與 `--status` 清單，確認舊執行檔被替換之實例可由可信前景行程與 TTY 補列為未確認候選，且於 `--dry-run`／`--reload` 一律保守略過（`Skipped(Unsupported)`，不可僅靠名稱重啟）。
- **窄窗與總逾時**：窄窗折行／截斷維持保守 `Unknown` 且進度列清除乾淨；`--status --timeout` 逾時時保留部分結果並安全跳過未確認節點。
- **`--reload` 隔離驗收**：同版實例完成原位續接驗證（`RestartedVerified`），更新器呼叫次數為 `0`（零升級），呼叫者／無 ID／草稿／忙碌／待授權全數安全略過，絕無自動跨帳號送出提示。
- **清理與資料保護**：隔離終端與暫存目錄完整清理，回報僅留存去識別化指標，不記錄私人識別資訊。

## 測試實作

### 合成資料與輔助程式

| 檔案路徑 | 用途 | 使用的測試 | 資料保護說明 |
|---|---|---|---|
| `tests/fixtures/terminal.rs` | 編譯為隔離終端機測試用之合成 AI CLI 替身執行檔，模擬 `codex`／`claude`／`agy` 的 `--version`、三工具已知閒置提示符與 footer、直接呼叫者探測（`caller`）、草稿（`draft`）、授權提示（`approval`）、忙碌轉閒置（`wait`）、新版啟動失敗（`rollback`）與 `/exit` 退出行為 | `tests/isolated.rs`／`isolated_terminals`、`isolated_iterm` | 100% 合成文字，不含任何真實對話、私人路徑、憑證或私人對話 ID |

### 顯式執行條件

| 測試名稱 | 需要的資源 | 成本 | 執行時機與授權 |
|---|---|---|---|
| 第一階段唯讀實機盤點（`ai-refresh --status`／`--dry-run`） | macOS 本機 `ai-refresh` release binary、本機 `tmux`／`iTerm2`（唯讀查詢） | 約 5–15 秒，零模型額度消耗、零工具更新、零終端機寫入 | P3 第一階段實機驗收；須使用者當次明示授權 |
| `tests/isolated.rs`／`isolated_terminals` | macOS 本機 `rustc`、`tmux`（獨立 socket `-S <tmp>/test.sock`）與 `/private/tmp` 暫存目錄 | 約 20–60 秒，零模型額度消耗、零真實工具更新、不觸碰預設 `tmux` server 或真實對話 | P3 第二階段隔離 `tmux` 實機驗收；須使用者當次明示授權；指令：`cargo test --locked --test isolated isolated_terminals -- --ignored --exact` |
| `tests/isolated.rs`／`isolated_iterm` | macOS 本機 `rustc`、`iTerm2`（Automation 權限，僅建立與關閉單一隔離視窗）與 `/private/tmp` 暫存目錄 | 約 20–60 秒，零模型額度消耗、零真實工具更新、不觸碰使用者真實 `iTerm2` 視窗 | P3 第二階段隔離 `iTerm2` 實機驗收；須使用者當次明示授權；指令：`cargo test --locked --test isolated isolated_iterm -- --ignored --exact` |
| 增量實機兩輪記憶驗收（`E2E-T05`，真實專用對話，禁止升級） | macOS 本機三套已登入帳號（`codex`、`claude`、`agy`）、專用隔離 `tmux` socket（必要時含專用 `iTerm2` 測試視窗）、隔離 `TempDir` 與 `AI_REFRESH_LOCK` | 約 2–5 分鐘，每工具僅 2 輪簡短純文字往返（極低額度）；**禁止任何工具升級**；不觸碰真實日常對話 | P3 增量驗收；須使用者當次明示授權使用少量帳號額度並完成專用終端清理 |
| Linux `/proc` 與 `tmux` 隔離驗收（尚未建立） | Linux 環境、`tmux`（獨立 socket）與暫存目錄 | 約 15–30 秒，零模型額度消耗 | P4 Linux 實機驗收；須使用者當次明示授權 |

### 案例追溯

| 案例 ID | 測試檔案與名稱 | 測試類型 | 執行類別 | 前置資料與失敗控制 | 實際呼叫 | 結果與副作用檢查 | 測試後清理 |
|---|---|---|---|---|---|---|---|
| E2E-T01 | `src/engine/test.rs`／`engine::test::offline_cli_transactions`、`two_panes_share_one_update`、`cask_catchup`、`footer_rechecked_before_exit` | 整合 | 預設 | 隔離 `AI_REFRESH_LOCK` 與合成假宿主／假更新器 | `cli::run_with_args(...)` → `RefreshEngine::with_dependencies` | 斷言 `0`/`10`/`11`/`12` 結束碼、JSON 報告與送鍵次數完全符合規則 | 自動清理 `TempDir` |
| E2E-T02 | `src/engine/test.rs`／`engine::test::lock_before_discovery`、`tests/coverage.rs`／`invalid_cli_stops_before_discovery` | 整合 | 預設 | `TempDir` 預先持有 `FileLock` 與清空 `PATH` | `cli::run_with_args`、`Command::new(CARGO_BIN_EXE_ai-refresh)` | 斷言鎖衝突回傳 `15`、參數衝突回傳 `2` 且零探索／零更新 | 自動釋放鎖並刪除 `TempDir` |
| E2E-T03 | 實機唯讀 CLI 驗收（`ai-refresh --status`／`--dry-run`；**2026-12-17 最終定稿，去識別化摘要**：Release binary 盤點 21 個實例，具明確 ID 18/21，無額外直連 `iTerm2`；磁碟版本 `codex 0.178.0`、`claude 2.1.351`、`agy 1.5.32`；最終狀態分布為閒置 15、忙碌 2、待授權 1、未知 3；代理對話 ID 比對命中呼叫者 `caller=1`） | 整合（命令列實機） | 顯式 | 本機已建置之 release `ai-refresh` binary，不取鎖、不更新、不送鍵 | `ai-refresh --status`、`ai-refresh --status --format json`、`ai-refresh --dry-run` | 確認三工具磁碟版本、去重、明確 ID、呼叫者對話 ID 比對與保守狀態分類、零副作用；不留存任何私人識別資訊 | 無副作用，無須清理（臨時輸出核對後刪除） |
| E2E-T04 | `tests/isolated.rs`／`isolated_terminals`、`isolated_iterm`（**2026-12-17 定稿通過**：真實隔離 `tmux` 與 `iTerm2` 皆通過三工具替身原位重啟驗證；隔離 `tmux` 另通過 `Claude` 內建 `/restart` 替身〔`native`、`native-conflict`〕、等待、草稿、授權、失敗自動復原、直接 pane 排除自身、脫離終端機拒絕正式更新與指定有效 `--protect-pane` 排除。**限制**：`iTerm2` 曾出現一次安全跳過後重跑通過，原因未重現；未指定 ID、更新失敗、已升級舊程序追齊由離線整合測試覆蓋） | 整合 | 顯式 | `/private/tmp` 隔離 `TempDir`、`tests/fixtures/terminal.rs` 合成替身執行檔、獨立 `tmux -S` socket、單一隔離 `iTerm2` 視窗與隔離 `AI_REFRESH_LOCK` | `RefreshEngine::with_dependencies`（真實 `TmuxHost`／`Iterm2Host` 限域包裝、`ProcInspector::system()`、受控 `UpdateExecutor`） | 斷言隔離終端機下之狀態分類、原位續接驗證（`RestartedVerified`）、安全略過（`Caller`／`NotIdle`）、單次復原（`RecoveredToPreviousVersion`）與零影響真實對話 | `Lab::drop` 自動執行 `tmux kill-server`、關閉單一測試 `iTerm2` session 並刪除 `TempDir` |
| E2E-T05 | 真實專用對話增量驗收（**2026-12-17 定稿，禁止升級**：`codex` 與 `agy` 各完成兩輪真實隨機碼明確 ID 續接通過〔`codex` 首輪另靠測試紀錄額外核對〕，保留歷史、無真實升級、測試終端與暫存已清理；**`claude` 受限未驗證真實重啟**：真實 `claude` TUI 於信任確認後退出，`-p` 模式因本機路由 `ECONNREFUSED` 未取得回覆） | 整合（命令列／專用隔離終端實機） | 顯式 | 專用隔離 `tmux -S` socket、空白 `TempDir`、隔離 `AI_REFRESH_LOCK`、合成無敏感隨機碼；嚴禁升級與嚴禁觸碰日常對話 | `codex`／`agy` 兩輪真實隨機碼明確 ID 原位續接、`claude` 真實 TUI／`-p` 探測與最終 Release 盤點 | 核對 `codex`/`agy` 跨重啟記憶一致與磁碟版本零變動，如實記錄 `claude` 本機路由受限未驗 | 測試終端與暫存目錄已清理，保留對話歷史，零影響真實日常對話 |
| E2E-T06 | `tests/isolated.rs`／`isolated_terminals`（`native`、`native-conflict`）與 `src/engine/test.rs`／`engine::test::claude_native_is_single_shot`（**2026-12-17 離線與隔離 `tmux` 替身通過**：無 `argv` ID 時靠 PID 證據以 `/restart` 成功續接驗證；錯誤 ID 只送出一次 `/restart` 且不補送 `/exit`；**真實 `claude` CLI 因 TUI 信任後退出及 `-p` 本機路由 `ECONNREFUSED` 未驗證真實 `/restart`**） | 整合／單元 | 顯式／預設 | 隔離 `tmux` socket 與合成 `Claude` 替身（含官方 footer `/restart`、無 `argv` ID PID 證據與錯誤 ID 衝突情境） | `RefreshEngine::with_dependencies` | 斷言優先 `/restart`、禁止從版本／一般文字猜測、無 `argv` ID 依 PID 證據成功、錯誤 ID 單發不二次退出、`Codex`/`Agy` 維持既有策略 | `Lab::drop` 自動銷毀隔離 `tmux` server 與 `TempDir` |
| E2E-T07 | `src/cli/test.rs`、`src/engine/test.rs`、`src/host/test.rs` 與 macOS 本機唯讀效能實測（**2026-12-21 `v0.2.0` 發行版定稿**）：離線 65 通過／0 失敗／2 忽略、13/13 正式檔覆蓋率最低 **91.16%**、`fmt` 與 release build 通過。實機唯讀對照：原 shell 舊版 **24.794 秒／12 列** → 新版 **1.030 秒／32 列**；另次 JSON 實測 **6.024 秒**，盤點 30 個 `tmux` 前景逐項吻合 + 2 個直連實例，其中 21/32 項身分無法完整確認只供盤點不可重啟。**限制**：樣本不同不可保證固定秒數；本次未執行真實重啟及真實工具更新，且尚未於 Linux 實機或遠端 CI 驗證 | 整合（離線＋macOS 唯讀實測） | 顯式／預設 | 本機唯讀盤點計時與離線隔離假宿主／假 PTY 環境（零升級、不動日常對話） | `ai-refresh --status`（預設／`--format json`）、`cli::test::*`、`engine::test::*`、`host::test::*` | 核對盤點耗時實測、30 `tmux` + 2 直連吻合、21/32 項未確認候選僅供盤點不可重啟、互動進度列清除、繁中表格與 `--reload` 零升級；不留存任何真實 pane 名稱或 ID | 無副作用，無須清理（不留存私人資訊） |
