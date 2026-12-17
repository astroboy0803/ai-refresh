# Codex CLI（`codex`）

## 基本資訊

| 項目 | 內容 |
|---|---|
| 類別 | 目標 CLI 工具 |
| 精確版本與來源 | 本機實測唯讀版本 `codex-cli 0.178.0`（macOS Homebrew Cask symlink `/opt/homebrew/bin/codex -> /opt/homebrew/Caskroom/codex/0.178.0/bin/codex`）；官方 release artifact hash 與完整來源 commit 未查證 |
| 用途 | 被 `ai-refresh` 盤點、更新與於閒置狀態下以明確 session ID 原位重啟 |
| 查證方式與日期 | 2026-12-16 唯讀核對 `--version`／`--help`／`resume --help`／`update --help` 與 symlink；2026-12-17 實機唯讀盤點確認磁碟版本 `0.178.0`，通過隔離 `tmux`／`iTerm2` 替身驗收，並完成真實專用對話兩輪隨機碼明確 ID 原位續接驗收（首輪另靠測試紀錄額外核對；測試終端與暫存已清理，保留歷史）；**未執行真實更新、未驗證 Linux 實機行為** |

### 官方文件

- 本機 CLI 內建說明：`codex --help`、`codex resume --help`、`codex update --help`。

### 已核對契約與限制

- **版本輸出格式**：`codex --version` 輸出 `codex-cli <semver>`（本機為 `codex-cli 0.178.0`）。
- **明確續接介面**：`codex resume [OPTIONS] [SESSION_ID] [PROMPT]` 接受 UUID 或 session name 作為明確 `[SESSION_ID]`，且 UUID 優先解析；另提供 `--last`，但 `ai-refresh` **禁止使用 `--last` 取代明確 ID**。
- **保留參數**：`codex resume` 支援 `-m`/`--model`、`-p`/`--profile`、`-s`/`--sandbox`、`-a`/`--ask-for-approval`、`-C`/`--cd`、`--add-dir`、`--enable`、`--disable`、`--search`、`--no-alt-screen`、`--no-daemon`、`--approve-for-me`、`--dangerously-bypass-approvals-and-sandbox`、`--dangerously-bypass-hook-trust`。
- **更新介面與安裝來源限制**：
  - 本機 `codex update --help` 顯示支援 `codex update`。
  - 但本機實際安裝來源為 Homebrew Cask（`/opt/homebrew/Caskroom/codex/<ver>/bin/codex`）；`codex update` 與 `brew upgrade --cask codex` 在 Homebrew 安裝環境的互動行為**尚未動態驗證**。
- **未驗證風險**：
  - 直接執行 `codex`（未帶 `resume <id>`）啟動的執行中行程，無法僅從 `argv` 取得明確 session ID；透過檔案或 SQLite 反查目前 PID 對應之唯一 session ID **尚未驗證**，實作不得推測，須回傳 `SkipMissingConversationId`。
  - 已於禁止升級前提下完成真實專用對話兩輪隨機碼明確 ID 續接驗收（首輪另靠測試紀錄額外核對）；尚未執行真實套件升級，且 TUI 畫面在不同版本間仍可能變動。

### 適用 Patch

無。

## 基本使用方式

```sh
codex --version
codex resume --help
codex resume <SESSION_ID>
```
