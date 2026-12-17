# Claude Code（`claude`）

## 基本資訊

| 項目 | 內容 |
|---|---|
| 類別 | 目標 CLI 工具 |
| 精確版本與來源 | 本機實測唯讀磁碟版本 `2.1.351`（2026-12-17 盤點；前次 2026-12-16 查證時為 `2.1.348 (Claude Code)`，macOS Homebrew Cask symlink `/opt/homebrew/bin/claude -> /opt/homebrew/Caskroom/claude-code@latest/<ver>/claude`）；官方 release artifact hash 與完整來源 commit 未查證 |
| 用途 | 被 `ai-refresh` 盤點、更新與於閒置狀態下以明確 session ID 原位重啟 |
| 查證方式與日期 | 2026-12-16 唯讀核對 `--version`／`--help`／`update --help` 與 symlink；2026-12-17 實機唯讀盤點確認磁碟版本 `2.1.351`，並完成離線單元／整合測試與隔離 `tmux`／`iTerm2` 替身驗收（含內建 `/restart` 優先、無 `argv` ID 依 PID 證據成功、錯誤 ID 單發不補送 `/exit`）；真實 `claude` TUI 於信任後退出且 `-p` 模式遇本機路由 `ECONNREFUSED` 未取得回覆，**未驗證真實 `claude` 重啟、未執行真實更新、未驗證 Linux 實機行為** |

### 官方文件

- 本機 CLI 內建說明：`claude --help`、`claude update --help`。
- 官方命令文件：`https://code.claude.com/docs/en/commands`（定義內建 `/restart` 與別名 `/update` 之適用條件）。

### 已核對契約與限制

- **版本輸出格式**：`claude --version` 輸出 `<semver> (Claude Code)`（本機為 `2.1.348 (Claude Code)`）。
- **明確續接介面**：
  - `-r, --resume [value]`：依 session ID 或名稱續接既有對話。
  - `--session-id <uuid>`：指定明確 UUID 啟動對話。
  - 另提供 `-c, --continue`，但 `ai-refresh` **禁止使用 `--continue` 取代明確 ID**。
  - `--fork-session` 會產生新 session ID，原位重啟時不得任意加入。
- **保留參數**：支援 `--model`、`--fallback-model`、`--permission-mode`（`acceptEdits` / `auto` / `bypassPermissions` / `manual` / `dontAsk` / `plan`）、`--agent`、`--add-dir`、`--allowedTools`/`--allowed-tools`、`--disallowedTools`/`--disallowed-tools`、`--mcp-config`、`--settings`、`--setting-sources`、`--strict-mcp-config`、`--verbose`、`--dangerously-skip-permissions`、`--allow-dangerously-skip-permissions`、`--chrome`/`--no-chrome`。
- **更新介面與套件管理員限制**：
  - `claude update --help` 明示：`Check for updates and install if available; package-manager installs update through the package manager`。
  - 本機實際安裝路徑為 `/opt/homebrew/Caskroom/claude-code@latest/2.1.348/claude`（cask 名稱含 `@latest`），不可寫死 `claude-code`；須由 `realpath` 動態辨識 cask 名稱或於無法辨識時回報不支援自動更新。
- **官方原地重啟命令（`/restart`，別名 `/update`）**：
  - 依 `https://code.claude.com/docs/en/commands`，Claude Code 於版本 `>= 2.1.288`、訂閱方案為 Pro／Max／Ultra、且執行於原生 macOS 或原生 Linux（**非 WSL**）環境時，提供原地套用更新並維持同一對話的 `/restart` 命令（`/update` 為別名）。
  - **嚴格判定邊界**：`ai-refresh` 僅在 Claude Code 官方狀態列／footer **明示** `/restart`（或 `/update`）可用時才認定支援；**禁止僅由版本號（即使 `>= 2.1.288`）或對話一般文字／歷史輸出猜測可用**。
- **未驗證風險**：
  - 直接執行 `claude`（未帶 `--resume`／`--session-id`）時，行程 `argv` 不含 session ID；目前尚未驗證安全唯一的 PID → session ID 反查方式，實作須保守標記 `SkipMissingConversationId`。
  - 真實 `claude` CLI 於本次驗收中 TUI 信任確認後退出、`-p` 模式因本機路由 `ECONNREFUSED` 未取得回覆；**未驗證真實 `claude` 原位重啟或真實兩輪對話續聊，亦未執行真實套件升級**。

### 適用 Patch

無。

## 基本使用方式

```sh
claude --version
claude --help
claude --resume <SESSION_ID>
```
