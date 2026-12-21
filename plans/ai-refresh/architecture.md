# ai-refresh 系統架構

## 架構總覽

`ai-refresh` 為單一純 Rust CLI 執行檔，透過可替換的系統抽象介面（`TerminalHost`、`ProcessInspector`、`UpdateExecutor`、`CommandRunner`、`Clock`）解耦外部終端機、行程表與套件更新器，使核心安全判定、重啟交易、驗證與復原可 100% 離線驗證。

```mermaid
flowchart TD
    Caller["使用者 / AI Agent (CLI)"] --> CLI["src/cli.rs (參數解析 / 輸出格式 / 語意結束碼)"]
    CLI --> Engine["src/engine.rs + scan.rs + update.rs (交易編排 / 並行盤點 / 按需更新 / 二次複核 / 驗證與復原)"]
    Engine --> Tools["src/tools.rs (FileLock 單實例鎖 / write_atomic_0600)"]
    Engine --> Host["src/host.rs + process.rs (TmuxHost / Iterm2Host / ProcInspector / CallerContext)"]
    Engine --> Tool["src/tool.rs (Adapter: 狀態分類 / 白名單參數 / 明確續接命令)"]
    Engine --> Model["src/model.rs (領域型別 / 狀態機 / RefreshReport)"]
    Host --> Tmux["tmux CLI (macOS / Linux)"]
    Host --> ITerm["iTerm2 osascript (僅 macOS 直連)"]
    Host --> Proc["OS 行程檢視 (macOS ps+sysctl+lsof / Linux procfs)"]
    Engine --> Bin["codex / claude / agy / brew 執行檔"]
```

## 實際模組劃分與責任邊界

| 模組 | 實際程式檔案 | 主要 SDD | 核心責任 |
|---|---|---|---|
| `model` | `src/model.rs` | [specs/model/spec.md](../../specs/model/spec.md) | 定義 `ToolKind`、`HostKind`、`RunMode`、`SessionState`、`SkipReason`、`InstanceAction`、`DiscoveredInstance`、`ToolVersionSummary`、`InstanceOutcome`、`ReportCounts`、`RefreshReport`、`RefreshRequest` |
| `host` | `src/host.rs`、`src/host/process.rs` | [specs/host/spec.md](../../specs/host/spec.md) | 實作 `CommandRunner`、`TerminalHost`（`TmuxHost`、`Iterm2Host`）、`ProcessInspector`（`ProcInspector`）、`CallerContext`、`shell_escape_posix`、`sanitize`；涵蓋 `tmux` 綁定與廣播檢查、`iTerm2` AppleScript 原子 TTY 核對與內嵌 `tmux` 去重、macOS `ps`+`sysctl(KERN_PROCARGS2)`+`proc_pidpath`+`lsof` 與 Linux `/proc` 解析 |
| `tool` | `src/tool.rs` | [specs/tool/spec.md](../../specs/tool/spec.md) | 實作 `ToolAdapter` 與統一 `Adapter(ToolKind)`；負責 fail-closed 狀態分類、嚴格白名單參數解析、明確對話 ID 驗證、安全續接命令重建、`/exit` 退出序列與致命續接錯誤偵測 |
| `engine` | `src/engine.rs`、`src/engine/scan.rs`、`src/engine/update.rs` | [specs/engine/spec.md](../../specs/engine/spec.md) | 實作 `RefreshEngine`、受控並行唯讀盤點與總逾時（`scan.rs`）、`UpdateExecutor`（`SystemUpdateExecutor`）、`Clock` 與內部 `Transaction`；負責 `AI_REFRESH_LOCK` 單實例鎖、按需更新與 `--reload` 同版續接、父 shell 擁有權驗證、`--wait` 輪詢、二次複核、優雅退出、四項重啟驗證與單次舊版復原 |
| `cli` | `src/cli.rs`、`src/lib.rs`、`src/main.rs` | [specs/cli/spec.md](../../specs/cli/spec.md) | `clap` 參數解析與互斥驗證、`run`/`run_with`/`run_with_args`、`text`/`json` 格式化輸出與語意結束碼映射 |
| `tools` | `src/tools.rs` | [file_lock](../../specs/tools/file_lock/spec.md)、[atomic_file](../../specs/tools/atomic_file/spec.md) | 集中提供 POSIX `flock` `FileLock` 與 `write_atomic_0600` |
| `bin` | `src/bin/coverage-run.rs`、`src/bin/coverage-gate.rs` | [coverage-run](../../specs/bin/coverage-run/spec.md)、[coverage-gate](../../specs/bin/coverage-gate/spec.md) | 依 `config/coverage.toml` 執行離線覆蓋率收集與逐檔 90% Line Coverage Gate |

## 核心執行管線（依現行實作）

1. **參數解析與單實例鎖**：
   - `src/cli.rs` 解析參數與互斥規則；`--status` 與 `--dry-run` 不取鎖。
   - `Refresh`／`RefreshWait` 模式取得單實例獨佔鎖（預設 `<temp_dir>/ai-refresh.lock`，可由環境變數 `AI_REFRESH_LOCK` 覆寫）；衝突回傳 `EngineError::LockBusy` → 結束碼 `15`。
2. **多宿主探索、TTY 去重與呼叫者排除**：
   - 依序呼叫 `TmuxHost::list()` 與 `Iterm2Host::list()`；單一宿主錯誤經 `sanitize` 收入 `warnings`，不中斷其他宿主。
   - 依 `(host, target_id, pid)` 排序，並以 `tty` 去重（同時 `Iterm2Host` 已排除含 `tmux` client 的 session）。
   - 僅保留前景目標工具唯一匹配且（在 `tmux` 下）祖先包含 `pane_pid` 之實例；命中 `CallerContext` 者標記 `Skipped(Caller)`。
3. **前置資格檢核與 `--wait` 輪詢（更新前先閘門）**：
   - 針對每個非呼叫者實例建立交易前檢查（`Transaction::prepare`）：
     1. 明確對話 ID 與白名單參數檢核（不符回傳 `MissingConversationId` 或 `Unsupported`）。
     2. 有效絕對路徑 `cwd` 檢核（否則 `MissingCwd`）。
     3. 執行檔路徑／版本一致性檢核（僅允許現行已安裝路徑或同 Homebrew Cask 舊版，否則 `Unsupported`）。
     4. 保守狀態檢核：`AwaitingApproval`/`Unknown` 立即略過；`Busy` 僅於 `--wait` 下於 `wait_timeout` 內每 2 秒輪詢至 `Idle`。
     5. 終端機綁定、前景唯一性與直接父行程為合法互動 shell（`bash`/`zsh`/`sh`）驗證。
4. **按需批次更新與同源 Caskroom 追齊**：
   - 僅於寫入模式、該工具至少有一個通過前置檢核的實例、且所有候選實例均仍在執行目前系統安裝版本時，才呼叫 `updater.update(tool)`。
   - 若本機已先行透過同源 Homebrew Cask 安裝較新版（`same_source` 通過且 `loaded < installed`），則跳過重複升級指令，直接以已安裝同源新版執行受控原位重啟。
   - 更新後重新核對同源性、版本未降級（`after >= before`）與穩定執行檔路徑未變；更新失敗則該工具全部實例標記 `Skipped(ToolUpdateFailed)`。
5. **二次複核（攔截更新後草稿／授權）、優雅退出、原位啟動、驗證與復原**：
   - 送出 `/exit` 前再次核對終端機綁定、安裝一致性、呼叫者狀態、PID／`argv`／`cwd`／`exe`／`loaded_version`／父 shell 未變，並重新判定畫面仍為 `Idle`（攔截更新期間新增之草稿輸入或授權提示）。
   - 透過 `deliver(..., "/exit", true)` 優雅退出，最長等待 15 秒直到舊 PID 結束且原父 shell 成為唯一前景且無子行程（逾時回傳 `FailedExitTimeout`，**不送 `SIGKILL`**）。
   - 靜默複核 250ms 確認 shell 穩定後送出 `cd -- <escaped_cwd> && <resume_cmd>`。
   - 最長 20 秒內驗證新 PID != 舊 PID、父 PID == 原 shell、執行檔／`cwd`／對話 ID／版本一致、無致命錯誤且穩定存活 ≥ 2 秒且畫面非空，通過標記 `RestartedVerified`。
   - 驗證失敗時，若原檔未刪且與新版路徑不同、shell 已就緒、舊版可執行且版本相符，嘗試單次舊版復原（成功標記 `RecoveredToPreviousVersion`，失敗標記 `FailedVerification`）；兩者皆保留 `manual_recovery_command` 與診斷原因，CLI 回傳結束碼 `12`。
