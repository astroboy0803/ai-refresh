# ai-refresh 操作手冊

本手冊說明 `ai-refresh` 的日常操作流程、安全檢查、現行實作限制與失敗復原步驟。公開介面與完整規格請見 [specs/cli/spec.md](../specs/cli/spec.md) 與 [specs/engine/spec.md](../specs/engine/spec.md)。

> **重要提醒（`v0.2.0` 發行版已定稿；本次未執行真實重啟及更新、未跑 Linux 或遠端 CI）**：本機已完成 65 通過／0 失敗／2 忽略、13/13 正式檔逐檔 ≥ 90% 覆蓋率門檻（最低 **91.16%**）、`rustfmt` 與 release build（`0.2.0`）通過。macOS 唯讀盤點實測：原 shell 舊版 **24.794 秒／12 列**改善至新版 **1.030 秒／32 列**；另次 JSON 實測 **6.024 秒**（30 個 `tmux` 前景逐項吻合 + 2 個直連實例，其中 21/32 項身分無法完整確認僅供盤點不可重啟；樣本不同不可保證固定秒數）。透過 Homebrew 安裝者可執行 `brew update && brew upgrade ai-refresh`（維持原始碼編譯）升級至 `0.2.0`。正式操作前請先以 `--status` 與 `--dry-run` 確認盤點結果。

## 1. 前置條件與環境權限

- **macOS `tmux`**：已安裝 `tmux`；僅處理未啟用 `synchronize-panes` 廣播、不在 copy-mode 且未死亡的 pane。
- **macOS 直連 `iTerm2`**：
  - 需於「系統設定 → 隱私權與安全性 → 自動化（Automation）」允許執行 `ai-refresh` 的終端機控制 `iTerm2`。
  - 若未授權或 `iTerm2` 未啟動，`ai-refresh` 會輸出 warning 並跳過 `iTerm2`，仍可正常盤點 `tmux`。
  - 在 `iTerm2` 中附掛 `tmux` client 的視窗會自動去重，改由 `tmux` pane 管理。
- **Linux `tmux`**：依賴 `/proc` 檢視行程，目前尚未於 Linux 實機驗收（待 P4）。
- **單實例鎖**：正式執行預設於系統暫存目錄建立 `ai-refresh.lock`（`0600`），可透過環境變數 `AI_REFRESH_LOCK` 指定替代路徑；`--status` 與 `--dry-run` 不取鎖。

## 2. 建議標準操作流程（三步驟）

### 步驟一：純唯讀盤點（`--status`）

```bash
ai-refresh --status
ai-refresh --status --timeout 30 --verbose
ai-refresh --status --quiet
ai-refresh codex --status --format json
```

> **`v0.2.0` 互動進度、窄窗、逾時與補列說明**：
> - **互動進度**：互動文字模式（`--format text`、`stderr` 為 TTY 且未帶 `--quiet`）會立即於 `stderr` 顯示階段與經過秒數、阻塞時每秒刷新（窄終端避免換行殘留）、結束前清除；`--format json` 與 `--quiet` 絕不輸出進度列。
> - **預設繁中表格與窄窗**：預設以台灣繁體中文表格顯示 `tmux session:window.pane`、實際／安裝版本、狀態、摘要與耗時；窄窗下若工具提示列或 footer 折行／截斷，保守判為 `Unknown` 不誤觸重啟。
> - **總盤點逾時**：`--status --timeout` 預設 `30` 秒，逾時時保留已完成確認的部分結果並於 `warnings` 說明，未完成確認之節點一律安全跳過。
> - **macOS 舊執行檔已被替換之未確認候選**：當 macOS 上舊執行檔已被替換致實體路徑失效時，盤點會由可信前景行程與 TTY 資料補列為未確認候選（避免 `--status` 漏列），但**絕不允許僅憑行程名稱或 `pane_current_command` 執行重啟**（於 `--dry-run`／正式模式一律保守略過）。

重點檢查項目：
1. 執行 `ai-refresh` 自身的終端機是否已標記 `Skipped(Caller)`。
2. 目標實例狀態是否為 `Idle`（`Busy`、`AwaitingApproval`、`Unknown` 皆不會被觸碰）。
3. 若提示列上留有未送出草稿文字（即使更新前為空，但在更新期間輸入草稿或跳出授權提示），送出 `/exit` 前的二次複核會將其判為 `Unknown` 或 `AwaitingApproval` 並立即跳過不動。
4. 啟動參數支援兩段式與等號形式之明確對話 ID（`codex resume <id>`、`claude --resume <id>`／`--resume=<id>`、`agy --conversation <id>`／`--conversation=<id>`／`--resume=<id>`）。
5. 若系統已先透過同源 Homebrew Cask 升級至新版，仍在執行同源舊版 Caskroom binary 的閒置實例可直接原位續接至新版，無須重複執行升級命令。

### 步驟二：非破壞性預演（`--dry-run`）

```bash
ai-refresh --dry-run
ai-refresh --dry-run --protect-pane %3
ai-refresh --dry-run --reload
```

`--dry-run` 不取鎖、不執行任何工具升級、不送出任何按鍵，僅顯示預計處置（`WouldRestart` 或具體略過原因）。

### 步驟三：正式執行更新與受控原位重啟

```bash
# 僅對存在安全可重啟候選的工具執行更新與受控原位重啟
ai-refresh

# 僅針對單一工具
ai-refresh claude

# 若有實例忙碌中，等待其轉為閒置（預設 300 秒，允許 1..=3600 秒）
ai-refresh codex --wait --wait-timeout 600

# 若無法自動定位呼叫者（如由脫離終端機的代理呼叫），須明確指定受保護之 tmux AI pane
ai-refresh --protect-pane %3
ai-refresh codex --protect-pane %3 --wait --wait-timeout 600

# v0.2.0：主動同版原位重啟續接（不執行升級；完整保留呼叫者、明確 ID、草稿、忙碌與二次複核保護）
ai-refresh --reload
ai-refresh codex --reload --wait --wait-timeout 300
```

> **`--reload` 限制提醒**：`--reload` 僅安全原位重啟同版實例並續接原明確對話，不執行任何工具或套件升級；**無法保證帳號切換成功，亦絕不自動跨帳號送出測試提示**。

## 3. 安全行為與常見略過原因說明

| 報告狀態／原因 | 意義與處置 |
|---|---|
| `Skipped(Caller)` | 執行 `ai-refresh` 自身所在的終端機，或由 `--protect-pane %NUMBER` 明確指定保護之 `tmux` pane，永遠排除不動 |
| `Skipped(UpToDate)` | 執行中實例與更新後版本相同，無須重啟 |
| `Skipped(NotIdle(Busy))` | 實例正在執行回合、出現 spinner 或有活躍子行程；可改用 `--wait` 或稍後再試 |
| `Skipped(NotIdle(AwaitingApproval))` | 畫面偵測到授權／信任確認關鍵字（含歷史輸出引發的保守誤判）；**永遠不會等待也不會觸碰** |
| `Skipped(NotIdle(Unknown))` | 畫面空白、含未送出草稿或無法精確匹配已知待機提示符；採保守不動 |
| `Skipped(MissingConversationId)` | 啟動參數無明確對話 ID（或含不允許字元／非白名單旗標），不以 `--last`/`--continue` 猜測，安全略過 |
| `Skipped(MissingCwd)` | 無法確認有效絕對路徑工作目錄，安全略過 |
| `Skipped(Unsupported)` | 直接父行程非支援之互動 shell（`bash`/`zsh`/`sh`）、含未列白名單參數（如 `--settings`/`--mcp-config`）、`tmux` 啟用廣播同步／copy-mode、或安裝來源屬未驗證套件管理員（如 `/Cellar/`、`node_modules`、`snap`、`nix`） |
| `Skipped(WaitTimeout)` | 啟用 `--wait` 後逾時仍忙碌，安全略過不動 |
| `Skipped(ToolUpdateFailed)` | 該工具升級指令失敗或版本核對失敗，略過該工具全部實例重啟 |
| `Skipped(Exited)` | 等待或二次複核期間原行程已結束或變更，安全略過 |

## 4. Claude 官方 `/restart` 優先重啟策略（已實作並通過離線與隔離 `tmux` 替身實測）

依 Claude Code 官方命令文件（`https://code.claude.com/docs/en/commands`），Claude Code 於版本 `>= 2.1.288`、Pro／Max／Ultra 方案且原生 macOS／Linux（**非 WSL**）環境提供原地重啟命令 `/restart`（`/update` 為別名）。`ai-refresh` 對三種工具的原位重啟分流規則如下：

1. **Claude 優先條件（嚴格不猜測）**：唯有同時確認實例處於安全閒置（`Idle`）且 **Claude Code 官方狀態列／footer 明示 `/restart`（或別名 `/update`）可用**時，才優先直接送出 `/restart`；絕不憑版本號（即使 `>= 2.1.288`）或對話一般文字猜測可用。
2. **未支援與不明處置**：
   - 若官方 footer 未明示 `/restart` 可用，且實例具備明確對話 ID 與合法互動父 shell，則回退既有策略：`/exit` 優雅退出 + `claude --resume <id>` 原位續接。
   - 若狀態或必要安全條件不明（例如無明確對話 ID 或非 `Idle`），一律保守跳過不動（零送鍵）。
3. **驗證與失敗不二次退出**：送出 `/restart` 後須驗證已切換至新版且維持同一對話；若驗證失敗或逾時，**絕不再送出 `/exit`**、不發送 `SIGKILL`、不關閉 pane，僅回報結束碼 `12` 與手動復原指令，請先確認畫面狀態後人工處理。
4. **Codex 與 agy**：未查到同等官方原位重啟命令，維持既有 `/exit` + 明確對話 ID 原位續接策略。

## 5. 驗證失敗與手動復原指南

若原位重啟發生退出逾時（`FailedExitTimeout`）、驗證失敗（`FailedVerification`）或已自動復原至舊版（`RecoveredToPreviousVersion`）：

1. CLI 一律回傳非零結束碼 `12`（即使自動復原舊版成功，仍明確回報新版升級異常）。
2. `ai-refresh` **絕不發送 `SIGKILL`，亦絕不關閉或銷毀原 pane／分頁**。
3. 若新行程已退回原互動 shell 且舊版執行檔仍存在且版本核對相符，系統最多嘗試一次自動復原舊版。
4. 報告中皆會輸出 `recovery:` 手動復原指令（含安全轉義的 `cd -- <cwd>` 與明確對話 ID），請於原 pane 確認 shell 狀態乾淨後貼上執行。

## 6. 現行已知限制與風險

- **`claude` 真實重啟未驗、無真實套件升級、未跑 Linux 或遠端 CI**：`codex` 與 `agy` 已於無真實升級下通過兩輪真實隨機碼明確 ID 續接驗收（`codex` 首輪另靠測試紀錄額外核對），但真實 `claude` TUI 於信任後退出且 `-p` 模式因本機路由 `ECONNREFUSED` 未取得回覆，尚未驗證真實 `claude` 重啟；Linux `/proc` 實機與 `.github/workflows/ci.yml` 遠端 CI 待 P4 驗收。
- **隔離 `iTerm2` 曾出現偶發安全跳過**：實測隔離 `iTerm2` 原位重啟時曾發生一次安全跳過（未破壞任何狀態）後重跑通過，具體原因尚未重現。
- **脫離終端機呼叫無法自動辨識自身（`caller=0`）**：當 `ai-refresh` 由脫離終端機的代理或背景程序執行時，PID 祖先鏈、`$TMUX_PANE`、`$ITERM_SESSION_ID` 與控制終端機 TTY 皆可能無法對應任何受管實例。此時 `--status`／`--dry-run` 會於 `warnings` 提示 `caller unresolved; specify --protect-pane %NUMBER`，正式更新（預設與 `--wait`）會主動拒絕執行並回傳結束碼 `1`；須以 `--protect-pane %NUMBER` 明確指定盤點結果中唯一存在的 `tmux` AI pane（若格式非 `%NUMBER` 回傳結束碼 `2`，若找不到或模糊回傳結束碼 `1`）。
- **授權關鍵字保守判定（Fail-Closed）**：狀態判定已將設定與既有核准詞（如 `auto-approve`、`approved`、`--approve-for-me`）降級歸類為 `Unknown` 而非 `AwaitingApproval`；但若可見終端機畫面歷史輸出仍包含其他授權／確認相關關鍵字，仍會保守歸類為 `AwaitingApproval` 且絕不等待或重啟，不應將其直接等同於實際待人工授權數。
- **macOS 舊執行檔已被替換的未確認候選**：升級或覆寫後仍在執行舊檔的行程，若實體路徑已無法查證，v0.2.0 會於盤點階段由可信前景行程與 TTY 資料補列顯示，但基於安全硬規則絕不憑名稱放行自動重啟（須人工確認或重啟）。
- **窄窗畫面保守降級**：終端機過窄導致提示列或 footer 折行／截斷時，狀態分類會保守降級為 `Unknown` 且零送鍵。
- **未帶明確對話 ID 啟動的實例**：直接輸入 `codex`/`claude`/`agy` 開啟的新對話因 `argv` 無明確 ID，一律被安全略過。
- **嚴格白名單參數限制**：含 `--settings`、`--mcp-config`、`--setting-sources` 或其他未列入白名單參數之實例一律拒絕重啟，以防遺失特殊組態。
- **安裝來源白名單限制**：僅允許標準 Homebrew Cask（`codex`、`claude-code`、`claude-code@latest`）與獨立執行檔自動更新；`/Cellar/`、`/node_modules/`、`/snap/`、`/nix/store/` 與未知 cask 名稱一律拒絕自動更新。
- **非 Caskroom 獨立執行檔復原限制**：原地覆寫升級（如 `agy update`）後若舊檔已不存在，新版啟動失敗時無法自動回滾舊版，僅能透過報告中的手動復原指令處理。
- **物理競態窗口（TOCTOU）**：送出 `/exit` 前雖有即時二次複核，仍建議勿在執行 `ai-refresh` 同瞬間於其他分頁手動送出輸入。
