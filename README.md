# ai-refresh

以單一純 Rust CLI 實作的終端機 AI CLI 版本盤點與受控批次更新工具，支援 **macOS／Linux 的 `tmux`** 以及 **macOS 直連 `iTerm2`** 中的 **Codex CLI（`codex`）**、**Claude Code（`claude`）** 與 **Antigravity CLI（`agy`）**。

> **目前專案狀態（`v0.2.0` 發行版已通過本機離線品質門檻與 macOS 唯讀盤點實測；尚未於 Linux 實機或遠端 CI 驗證）**：本機已完成 **65 通過／0 失敗／2 忽略**、Coverage Gate **13/13 正式檔逐檔達標（最低 91.16%，門檻 90%）**、`cargo fmt --all -- --check` 通過、release build（`0.2.0`）通過與 SHA-256 索引定稿。macOS 唯讀盤點實測：原 shell 舊版 **24.794 秒／12 列**改善至新版 **1.030 秒／32 列**；另次 JSON 實測 **6.024 秒**（30 個 `tmux` 前景逐項吻合 + 2 個直連實例，其中 21/32 項身分無法完整確認僅供盤點不可重啟；樣本不同不可保證固定秒數）。本次 `v0.2.0` **未執行真實重啟及真實工具更新**，亦未預先宣稱遠端 CI 或 Linux 實機通過。

## 核心安全原則

- **排除呼叫者與脫離終端機保護**：透過 PID 祖先鏈、`$TMUX_PANE`、`$ITERM_SESSION_ID`、控制終端機 TTY 與 `tmux` pane 根 PID 多維比對，絕不停止或重啟執行 `ai-refresh` 自身的終端機；當程式從脫離終端機的環境（例如背景代理）執行致無法自動定位呼叫者（`caller=0`）時，唯讀／預演模式輸出 warning，正式更新模式則拒絕執行，除非以 `--protect-pane %NUMBER` 明確指定唯一受保護之 `tmux` AI pane。
- **Fail-Closed 保守判定（忙碌／待授權／未知一律不動）**：唯有同時確認無活躍子行程、無授權／忙碌特徵且畫面為已知空提示符（或已知狀態列 footer 緊接空提示符，不跨過未辨識行）才判為 `Idle`；提示列含未送出草稿文字會落入 `Unknown` 不動。更新完成後、送出 `/exit` 前必做二次複核，若期間出現草稿或授權提示立即跳過。
- **父 Shell 擁有權與終端機綁定檢核**：重啟前必須確認目標主行程的直接父行程為合法互動 shell（`bash`/`zsh`/`sh`），且 `tmux` pane 未開啟 `synchronize-panes` 廣播同步、不在 copy-mode；`iTerm2` 寫入時由 AppleScript 原子核對 TTY 一致。
- **按需更新、同源 Caskroom 舊版追齊與版本確實變更才重啟**：僅當某工具存在至少一個通過前置安全檢核的候選實例時才執行升級；若本機已先行安裝同源 Homebrew Cask 較新版而舊實例仍在執行同源舊版，則免重複系統更新直接安全續接新版；版本未變更、降級或更新失敗者絕不重啟。
- **保留明確對話 ID（含等號形式）、`cwd` 與嚴格白名單參數**：僅使用明確續接參數（`codex resume <id>`、`claude --resume <id>`、`agy --conversation <id>`），同時相容等號形式輸入（`--resume=<id>`、`--conversation=<id>`），**禁止以 `--last` 或 `--continue` 取代明確 ID**；僅保留各工具白名單內安全旗標，含 `--settings`、`--mcp-config` 或未列白名單參數者一律安全略過。
- **macOS `iTerm2` 與 `tmux` 自動去重**：在 `iTerm2` 內附掛 `tmux` client 的 session 自動交由 `tmux` 逐 pane 管理。
- **二次複核、重啟後驗證與失敗復原**：送出 `/exit` 前即時二次複核；退出逾時（15 秒）絕不 `SIGKILL`；原位啟動後於 20 秒內驗證新 PID、父 shell、執行檔、`cwd`、對話 ID、版本與 2 秒穩定存活；失敗或自動復原舊版皆回傳結束碼 `12`，絕不關閉 pane 並提供手動復原指令。
- **最小信任鏈與精確鎖定依賴**：執行期直接依賴 `clap 4.6.10`、`serde 1.0.230`、`serde_json 1.0.157`、`libc 0.2.191`、`toml 0.8.23`（開發測試依賴 `tempfile 3.27.0`），全數精確鎖定於 `Cargo.toml` 與 `Cargo.lock`。

## 安裝與升級

### 透過第三方 Homebrew Tap 安裝與升級（原始碼編譯）

公開 tap `astroboy0803/homebrew-tap` 提供 `ai-refresh` `0.2.0` 的固定 Git commit 原始碼建置（建置期依賴 Rust，尚非預編譯 bottle）：

```bash
# 首次安裝（Homebrew 6+ 須先檢視 Formula 並明確信任）
brew tap astroboy0803/tap
brew trust --formula astroboy0803/tap/ai-refresh
brew install astroboy0803/tap/ai-refresh

# 由 0.1.0 升級至 0.2.0
brew update
brew upgrade ai-refresh
```

### 從原始碼建置（Rust）

```bash
cargo build --release --locked --offline --bin ai-refresh
install -m 755 target/release/ai-refresh ~/.local/bin/ai-refresh
```

## 指令一覽

```bash
# 檢視說明與版本（輸出至 stdout，結束碼 0）
ai-refresh --help
ai-refresh --version

# 唯讀盤點所有工具與終端機實例（零副作用、不取鎖；v0.2.0 預設繁中表格，含 --timeout 預設 30 秒、--verbose/--quiet）
ai-refresh --status
ai-refresh --status --timeout 30 --verbose
ai-refresh --status --quiet
ai-refresh codex --status --format json

# 預演即將執行的更新與重啟計畫（零副作用、不取鎖）
ai-refresh --dry-run

# v0.2.0：主動同版原位重啟續接（不執行升級；保留全部安全閘門，無法保證帳號切換成功、不自動跨帳號送出提示）
ai-refresh --dry-run --reload
ai-refresh --reload

# 批次更新並僅原位重啟「確定閒置、版本變更、具明確對話 ID、具父 shell 擁有權、非呼叫者」的實例
ai-refresh
ai-refresh claude

# 等待忙碌中實例轉為閒置後再重啟（預設 300 秒，範圍 1..=3600 秒；不等待待授權或未知實例）
ai-refresh --wait
ai-refresh agy --wait --wait-timeout 600

# 脫離終端機（如背景代理）無法自動定位呼叫者時，正式更新須明確指定受保護之 tmux AI pane
ai-refresh --dry-run --protect-pane %3
ai-refresh --protect-pane %3
```

## 穩定語意結束碼

| 結束碼 | 意義 |
| :---: | :--- |
| `0` | 成功（`--help`／`--version` 寫入 `stdout`、`--status`／`--dry-run` 完成，或正式執行所有需重啟實例均已成功驗證） |
| `2` | CLI 參數錯誤、互斥旗標衝突或 `--wait-timeout` 越界（錯誤寫入 `stderr`、`stdout` 為空） |
| `10` | 部分完成（有非呼叫者且非已最新之實例因忙碌、待授權、未知、逾時、缺對話 ID 或不受支援而安全略過） |
| `11` | 目標工具更新失敗（該工具實例一律略過重啟） |
| `12` | 至少一項實例退出逾時、驗證失敗，或新版失敗後已復原至舊版（報告附診斷與手動復原指令） |
| `15` | `LOCK_BUSY`（另一 `ai-refresh` 實例執行中；鎖檔預設於系統暫存目錄，可由 `AI_REFRESH_LOCK` 覆寫） |
| `1` | 無法辨識呼叫者且未提供 `--protect-pane %NUMBER`、指定保護目標不存在／模糊，或其他系統／宿主／I/O 致命錯誤 |

## 支援與查證矩陣

| 目標 | 定位 | 目前狀態 |
|---|---|---|
| macOS `tmux` | 核心支援 | 54 通過／0 失敗／2 ignored、12/12 Coverage Gate（最低 91.74%）、`fmt` 與 release 通過；隔離 `tmux` 實測通過（含 `Claude` `/restart` 替身、`native-conflict` 單發不補送、等待／草稿／授權／失敗復原／呼叫者保護），最終盤點 21 實例（`caller=1`）；**無真實升級** |
| macOS 直連 `iTerm2` | 核心支援（非 `tmux` client） | 唯讀實機盤點（`unique ID` 查詢與內嵌 `tmux` 去重正常）與隔離 `iTerm2` 視窗三工具替身原位重啟通過（曾一次安全跳過後通過，原因未重現）；**無真實升級** |
| Linux `tmux` | 核心支援 | 合成 `/proc` 離線測試通過、已定義 CI；**未跑 Linux 實機或遠端 CI**（待 P4） |
| `codex` / `agy` | 核心支援 | 磁碟版本 `codex 0.178.0`、`agy 1.5.32`；已於無真實升級下通過兩輪真實隨機碼明確 ID 原位續接驗收（`codex` 首輪另靠測試紀錄額外核對，測試終端與暫存已清理、保留歷史） |
| `claude` | 核心支援 | 磁碟版本 `2.1.351`；已實作官方 footer `/restart` 優先（別名 `/update`）並通過離線與隔離 `tmux` 替身實測（無 `argv` ID 依 PID 證據成功、錯誤 ID 單發不補送）；真實 TUI 信任後退出且 `-p` 本機路由 `ECONNREFUSED`，**未驗證真實 `claude` 重啟或真實升級** |
| **`v0.2.0` 發行版** | 本機定稿（待遠端 CI 與 Linux 實機驗收） | 65 通過／0 失敗／2 忽略、13/13 覆蓋率最低 **91.16%**、`fmt` 與 release 通過；原 shell 盤點 **24.794s／12 列 → 1.030s／32 列**，另次 JSON 實測 **6.024s**（30 `tmux` 前景逐項吻合 + 2 直連，21/32 項身分無法完整確認只供盤點不可重啟；樣本不同不保證固定秒數）；**未執行真實重啟及更新、未跑 Linux 或遠端 CI** |
| Windows / 其他終端機 | 不支援 | 不在範圍內 |

## 專案文件入口

| 用途 | 路徑 |
|---|---|
| 詳細操作手冊、安全檢核與故障排除 | [docs/manual.md](docs/manual.md) |
| 總計畫、已確認需求、風險限制與分期 | [plans/ai-refresh/plan.md](plans/ai-refresh/plan.md) |
| 系統架構與實際模組配置 | [plans/ai-refresh/architecture.md](plans/ai-refresh/architecture.md) |
| 未完成待辦與驗收步驟 | [plans/ai-refresh/tasks.md](plans/ai-refresh/tasks.md) |
| AI 代理治理與工作規範 | [AGENTS.md](AGENTS.md) |
| 開發與 SDD／BDD／TDD 標準 | [standards/README.md](standards/README.md) |
| 程式與 SDD 索引（SHA-256 已定稿） | [specs/index.md](specs/index.md) |
| 第三方依賴與外部工具查證 | [dependencies/README.md](dependencies/README.md) |
