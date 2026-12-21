# ai-refresh 總計畫與需求定案

## 目的

建立一套單一純 Rust CLI 工具（`ai-refresh`），在 **macOS／Linux 的 `tmux`** 以及 **macOS 直連 `iTerm2`** 環境中，安全地執行 **Codex CLI（`codex`）**、**Claude Code（`claude`）** 與 **Antigravity CLI（`agy`）** 的版本盤點、批次更新與受控原位重啟，避免開發者在多終端機並行開發時手動逐一重啟對話，同時以嚴格保守原則保護正在運作中的對話。

## 適用範圍與平台邊界

| 範圍項目 | 支援定位 | 目前查證與驗收狀態 |
|---|---|---|
| `tmux`（macOS） | 核心支援目標 | 已完成 54 離線測試、最終 Release 唯讀實機盤點（21 實例，`caller=1`）與隔離 `tmux` 顯式驗收通過（含 `Claude` `/restart` 替身、等待／草稿／授權／失敗復原／呼叫者保護）；**無真實升級** |
| `tmux`（Linux） | 核心支援目標 | 已完成 `/proc` 離線實作與合成單元測試；**尚未實機驗收**（待 P4 顯式測試） |
| `iTerm2` 直連（macOS） | 核心支援目標（僅限非 `tmux` client 連線的原生 session） | 已完成 `unique ID` 修正、唯讀實機盤點（內嵌 `tmux` 去重正常）與隔離 `iTerm2` 視窗三工具替身原位重啟通過（曾一次安全跳過後通過，原因未重現）；**無真實升級** |
| Windows / WSL / 其他終端機（Terminal.app、WezTerm、Kitty、Alacritty） | 不在支援範圍 | 不支援，不得宣稱支援 |
| `codex`（Codex CLI） | 核心支援目標 | 磁碟版本 `0.178.0`；已通過隔離替身與真實專用對話兩輪隨機碼明確 ID 續接驗收（首輪另靠測試紀錄額外核對，無真實升級） |
| `claude`（Claude Code） | 核心支援目標 | 磁碟版本 `2.1.351`；已實作官方 footer `/restart` 優先並通過離線與隔離 `tmux` 替身實測（無 `argv` ID 依 PID 證據成功、錯誤 ID 單發不補送）；真實 TUI 信任後退出且 `-p` 遇本機路由 `ECONNREFUSED`，**未驗證真實重啟或真實升級** |
| `agy`（Antigravity CLI） | 核心支援目標 | 磁碟版本 `1.5.32`；已通過隔離替身與真實專用對話兩輪隨機碼明確 ID 續接驗收（無真實升級） |

> **未驗證不得聲稱支援原則**：macOS 已完成最終 Release 唯讀盤點（21 實例，ID 18/21，閒置 15／忙碌 2／待授權 1／未知 3，`caller=1`）、隔離 `tmux`／`iTerm2` 替身驗收與 `codex`/`agy` 真實兩輪明確 ID 續接驗收，但**真實 `claude` 重啟（受本機路由 `ECONNREFUSED` 與 TUI 信任後退出限制）、真實套件升級、Linux 實機與遠端 CI 均尚未驗證**。任何未經實機動態驗證的環境或畫面版面，程式一律採 fail-closed（降級為 `Unknown` 或略過），絕不推測重啟。

## 核心需求（已確認並與現行實作對齊）

### 1. CLI 介面契約

```text
ai-refresh [codex|claude|agy] [--protect-pane %NUMBER] [--status [--timeout <secs>]] [--dry-run] [--reload] [--wait] [--wait-timeout <secs>] [--format text|json] [--verbose | --quiet]
```

- **目標工具選填**：未指定工具時處理 `codex`、`claude`、`agy` 三種工具；指定單一工具時僅處理該工具。
- **運作模式**：
  - 預設：盤點目前實例 → 僅針對有安全可重啟候選的工具執行更新 → 對「確定閒置、版本已變更、具備明確對話 ID 與 `cwd`、具可驗證互動父 shell 擁有權、且非呼叫者」的實例執行原位重啟、驗證與必要復原。
  - `--status`：純唯讀盤點模式。**不取寫入鎖、不執行更新、不傳送任何鍵盤輸入、不觸碰任何行程**；v0.2.0 預設 30 秒總盤點逾時（可由 `--timeout <secs>` 指定），逾時保留部分結果並安全跳過未確認節點。
  - `--dry-run`：非破壞性預演模式。顯示各實例預計處置（`WouldRestart` 或略過原因），**不取寫入鎖、不執行更新、不傳送任何輸入**；支援 `--dry-run --reload`。
  - `--reload`（v0.2.0）：主動同版原位重啟續接模式，**不執行任何工具或套件升級**；保留全部安全閘門（呼叫者保護、明確 ID、草稿、忙碌、二次複核），**無法保證帳號切換成功，禁止自動跨帳號送出提示**。
  - `--verbose`／`--quiet`（v0.2.0）：預設 `--format text` 以台灣繁體中文表格顯示 `tmux session:window.pane`、實際與安裝版本、狀態與摘要耗時；互動 TTY `stderr` 立即顯示階段與經過秒數、每秒刷新、退出清除；`--verbose` 顯示診斷、`--quiet` 只顯示結果且關閉進度列；`--format json` 不受污染且維持既有格式相容。
  - `--wait`：搭配正式更新或 `--reload` 使用。若目標實例為 `Busy`，於 `--wait-timeout`（預設 `300` 秒，範圍 `1..=3600`）內以每 2 秒輪詢等待其轉為 `Idle`，轉為 `Idle` 後再進入更新（或同版續接）與二次複核重啟；逾時仍忙碌則標記 `WaitTimeout` 安全略過。**`AwaitingApproval` 與 `Unknown` 絕不等待也不觸碰**。
  - 衝突規則：`--status` 與 `--dry-run`、`--reload`、`--wait`、`--wait-timeout` 互斥；`--dry-run` 與 `--wait`、`--wait-timeout` 互斥（允許 `--dry-run --reload`）；`--verbose` 與 `--quiet` 互斥；`--timeout` 僅限 `--status`；`--wait-timeout` 必須搭配 `--wait`（衝突或越界回傳結束碼 `2`）。

### 2. 安全防呆硬規則（不可妥協）

1. **排除呼叫者（Caller Exclusion）與脫離終端機強制保護**：
   - 透過多維比對識別並排除執行 `ai-refresh` 自身所在的終端機：PID 祖先鏈（最多回溯 128 層至 PID 1）、`$TMUX_PANE`、`$ITERM_SESSION_ID`（完整值或冒號後 UUID）、控制終端機 TTY（`ttyname`）與 `tmux` pane 根 PID。命中即標記 `SkipReason::Caller`，絕不操作。
   - 若從脫離終端機的環境（例如背景代理）呼叫導致自動辨識為 `caller=0`，唯讀／預演模式於 `warnings` 提示，正式更新模式拒絕執行（結束碼 `1`）；須透過 `--protect-pane %NUMBER` 明確指定盤點結果中唯一存在的 `tmux` AI pane 作為排除目標（格式不符回傳結束碼 `2`，找不到或模糊回傳結束碼 `1`）。
2. **忙碌／待授權／未知一律不動（Fail-Closed）**：
   - 嚴格優先序：`空白畫面 → Unknown` > `授權／確認／信任關鍵字 → AwaitingApproval` > `活躍子行程或忙碌特徵／spinner → Busy` > `精確空提示符或已知 footer 狀態列＋空提示符 → Idle` > `其餘一律 Unknown`。
   - 絕不跨過未辨識行回頭找舊提示符；若提示列有未送出草稿（如 `› draft`），一律落入 `Unknown` 不動。
   - **更新後二次複核**：即使更新前確認為 `Idle`，更新後送出 `/exit` 前仍會重查畫面；若此時使用者已輸入草稿或出現授權提示，立即中止並略過（零送鍵）。
3. **嚴格父 Shell 擁有權與終端機綁定檢核**：
   - 必須確認目標工具主行程的父行程為可驗證互動 shell（`/bin/bash`、`/bin/zsh`、`/bin/sh`、`/usr/bin/bash`、`/usr/bin/zsh`，且僅含 `-i`/`-l`/`-il`/`-li`/`--login` 參數、同 TTY、未刪除），否則以 `SkipReason::Unsupported` 拒絕重啟。
   - `tmux` 送鍵前透過 `tmux display-message` 核對 `pane_id`、`pane_tty`、`synchronize-panes` 為關閉（拒絕廣播同步 pane）、`pane_in_mode == 0`（拒絕 copy-mode）、`pane_dead == 0`。
   - `iTerm2` 寫入前於 AppleScript 內原子核對 `tty of s` 仍符合預期 TTY，否則拒絕寫入。
   - 同一 TTY 若出現多個前景目標工具行程，一律略過不管理。
4. **按需更新、同源 Caskroom 舊版追齊與版本確實變更才重啟**：
   - 僅當某工具存在至少一個通過前置安全檢核的候選實例時才執行更新；若本機已先裝妥同源 Homebrew Cask 較新版且實例仍在跑同源 Caskroom 舊版（同 prefix、同 cask 名、同相對路徑、版本遞增），免重複執行升級指令，直接原位續接至已安裝同源新版。
   - 套件管理員白名單：僅允許 `/opt/homebrew`、`/usr/local`、`/home/linuxbrew/.linuxbrew` 底下的 `codex`、`claude-code`、`claude-code@latest` 走 `brew upgrade --cask`，其餘 `agy`/獨立安裝走 `<stable> update`；凡路徑位於 `/Cellar/`、`/node_modules/`、`/snap/`、`/nix/store/` 或未知 Cask 名稱，一律拒絕自動更新（`unverified installation`）；版本降級或跨來源亦拒絕。
   - 版本未變更標記 `SkipReason::UpToDate`，絕不重啟；工具更新失敗標記 `SkipReason::ToolUpdateFailed`，該工具全部實例不重啟。
5. **保留明確對話 ID（含等號形式）、`cwd` 與嚴格白名單參數**：
   - **禁止以 `--continue` 或 `--last` 取代明確對話 ID**。對話 ID 僅允許以 ASCII 英數字開頭且僅含 `[A-Za-z0-9_-]`，支援兩段式與等號形式（`claude --resume=<id>`、`agy --conversation=<id>`／`--resume=<id>`），拒絕重複指定 ID。
   - 各工具明確續接格式：`codex resume [白名單參數] <id>`、`claude --resume <id> [白名單參數]`、`agy --conversation <id> [白名單參數]`。
   - 僅保留各工具明確白名單內之安全旗標；任何未知或敏感旗標（如 `--settings`、`--mcp-config`、`--setting-sources`）、空值、以 `-` 開頭之參數值或控制字元一律拒絕重啟，防止誤傳或漏傳關鍵組態。
6. **Claude 官方 `/restart` 優先重啟、原位重啟後驗證與失敗復原**：
   - **Claude 優先 `/restart`（已實作並通過離線與隔離 `tmux` 替身實測）**：依 `https://code.claude.com/docs/en/commands`（版本 `>= 2.1.288`、Pro／Max／Ultra、原生 macOS／Linux 非 WSL），當 `Claude` 更新後於安全閒置（`Idle`）狀態且**官方 footer 明示 `/restart`（別名 `/update`）可用**時，優先直接送出 `/restart`（禁止從版本號或一般文字猜測；無 `argv` ID 時於具備唯一 PID 證據下亦可驗證）；未支援時回退既有 `/exit` + `claude --resume <id>`；不明時保守跳過。送出 `/restart` 後須驗證同一對話與新版本，**驗證失敗絕不二次送出 `/exit`**，回報結束碼 `12`。`Codex` 與 `agy` 未查到同等官方命令，保留既有策略。
   - **既有策略二次複核與驗證復原**：送鍵前即時二次複核，確認終端機仍綁定、呼叫者狀態未變、PID／`argv`／`cwd`／`exe` 與父 shell 未變、仍為 `Idle`。
   - 送出 `/exit` 後最長等待 15 秒確認原 PID 退出且原父 shell 重回唯一前景（無子行程）；**絕不發送 `SIGKILL`**，逾時回報 `FailedExitTimeout`。
   - 原位送出 `cd -- <escaped_cwd> && <resume_cmd>` 後最長等待 20 秒驗證：新 PID != 舊 PID、父 PID 為原 shell、`exe` 符合新版、未刪除、`cwd` 一致、明確對話 ID 一致、版本一致、無致命續接錯誤，且穩定存活至少 2 秒且畫面非空。
   - 驗證失敗或自動復原至舊版後，皆回傳非零結束碼 `12`（即使復原成功仍視為異常事件），絕不關閉 pane，並提供 `manual_recovery_command`。
7. **資料保護與最小信任鏈**：
   - 單一純 Rust 執行檔，執行期直接依賴 5 個主流 crate（`clap 4.6.10`、`serde 1.0.230`、`serde_json 1.0.157`、`libc 0.2.191`、`toml 0.8.23`）與 1 個測試開發依賴（`tempfile 3.27.0`），全數精確鎖定於 `Cargo.toml` 與 `Cargo.lock`。
   - 嚴禁將真實對話內容、完整畫面捲動輸出、憑證或個人路徑寫入 repo、fixture 或診斷日誌。

## 現行限制與風險摘要

1. **`claude` 真實重啟、真實升級與 Linux／遠端 CI 尚未驗證**：macOS 已完成最終 Release 唯讀盤點（21 實例，ID 18/21，閒置 15／忙碌 2／待授權 1／未知 3，`caller=1` 代理對話 ID 比對）、54 離線測試、12/12 Coverage Gate（最低 91.74%）、隔離 `tmux`（含 `Claude` `/restart` 替身）與隔離 `iTerm2` 實測，以及 `codex`/`agy` 兩輪真實隨機碼明確 ID 續接驗收；惟真實 `claude` TUI 於信任後退出且 `-p` 模式因本機路由 `ECONNREFUSED` 未取得回覆，尚未驗證真實 `claude` 重啟，且未執行真實套件升級，Linux `/proc` 與遠端 CI 尚待 P4 驗收。
2. **隔離 `iTerm2` 偶發安全跳過**：實測隔離 `iTerm2` 原位重啟時曾出現一次安全跳過後重跑通過，具體原因尚未重現。
3. **脫離終端機呼叫無法自動定位自身（`caller=0`）**：由背景代理脫離終端機執行時無法自動排除自身，正式更新須明確提供 `--protect-pane %NUMBER`，否則拒絕執行（結束碼 `1`）。
4. **授權關鍵字保守判定限制**：已將設定與既有核准詞（`auto-approve`、`approved`、`--approve-for-me`）降級歸類為 `Unknown`；若歷史畫面輸出仍含其他授權關鍵字，仍會保守判為 `AwaitingApproval` 不動，不應直接等同於實際待授權數。
2. **無明確對話 ID 的實例一律略過**：直接以 `codex`/`claude`/`agy` 啟動（`argv` 無明確 ID）的實例目前無法安全反查唯一 ID，一律標記 `SkipReason::MissingConversationId`。
3. **非白名單參數實例一律略過**：含 `--settings`、`--mcp-config` 或未列入白名單參數之實例會被保守拒絕重啟，避免重啟後遺失客製化設定。
4. **受支援互動 Shell 與安裝來源限制**：僅支援常見 POSIX shell（`bash`/`zsh`/`sh` 且僅含 login/interactive 旗標）作為直接父行程；透過 `/Cellar/`、`node_modules`、`snap`、`nix` 安裝之工具不支援自動更新。
5. **非 Caskroom 獨立安裝的版本比對限制**：獨立執行檔（如 `agy`）目前無法由路徑直接推導行程載入版本（`loaded_version = None`），版本比對依賴更新前後 `installed()` 差異；原地覆寫升級後舊檔若已消失，驗證失敗時無法自動回滾舊版，僅提供手動復原指令。
6. **物理競態窗口（TOCTOU）**：二次複核與送鍵間仍有極短物理窗口，建議勿於執行 `ai-refresh` 同時在其他分頁送出新提示。

## 開發與交付分期

| 階段 | 目標 | 放行條件 / 目前狀態 |
|---|---|---|
| **P0：治理、需求與 SDD 全套文件** | 完成基礎規範、需求、架構、全套 SDD、依賴查證與操作手冊 | **已完成** |
| **P1：核心模組離線實作與單元／整合測試** | 完成全部 `src/` 模組實作（含 Claude 內建 `/restart` 優先與代理對話 ID 呼叫者比對）、`.github/workflows/ci.yml` 與 54 離線測試 | **已完成**（54 通過、0 失敗、2 ignored、`cargo fmt --all -- --check` 通過、release build 通過；尚未於 Linux 或遠端 CI 實跑） |
| **P2：Coverage Gate 驗收與 SHA-256 索引定稿** | 執行 `coverage-run` + `coverage-gate` 驗證 12/12 正式檔逐檔達標（最低 91.74%），定稿 `specs/index.md` | **已完成** |
| **P3：macOS 唯讀盤點、隔離實機與增量兩輪記憶驗收（須明示授權）** | 完成最終 Release 唯讀盤點（21 實例）、隔離 `tmux`/`iTerm2` 顯式驗收與 `codex`/`agy` 兩輪真實隨機碼明確 ID 續接（無真實升級、測試終端與暫存已清理） | **已完成**（`claude` 因真實 TUI 信任後退出及 `-p` 本機路由 `ECONNREFUSED` 未驗證真實重啟；`iTerm2` 曾一次安全跳過後通過、原因未重現） |
| **`v0.2.0` 發行版** | macOS 盤點效能改善（共用每輪 `ps` 快照、只查目標程序、限制並行、正式操作前重新查證）、`src/engine/scan.rs`、macOS 舊執行檔補列未確認候選（禁僅靠名稱重啟）、窄窗保守判定、互動 `stderr` 進度列、`--status --timeout`（預設 30s）、預設繁中表格／`--verbose`/`--quiet`/JSON 相容、`--reload` 與 `--dry-run --reload` | **已核准發布 `v0.2.0`**（65 通過／0 失敗／2 忽略、13/13 覆蓋率最低 **91.16%**、`fmt` 與 release 通過；原 shell 盤點 **24.794s／12 列 → 1.030s／32 列**，另次 JSON 實測 **6.024s** 含 30 `tmux` 前景逐項吻合 + 2 直連、21/32 項身分未完整確認只供盤點不可重啟；樣本不同不保證秒數；未執行真實重啟及更新、未跑 Linux 或遠端 CI） |
| **P4：Linux 與遠端 CI 實機驗收（須明示授權）** | 於 Linux 實機驗證 `/proc` 與 `tmux`，並驗證遠端 GitHub Actions CI（Linux／macOS 矩陣與 tag 打包） | **待執行（未跑 Linux 或遠端 CI）** |
