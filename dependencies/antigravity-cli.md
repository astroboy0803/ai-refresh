# Antigravity CLI（`agy`）

## 基本資訊

| 項目 | 內容 |
|---|---|
| 類別 | 目標 CLI 工具 |
| 精確版本與來源 | 本機實測唯讀版本 `1.5.32`（獨立執行檔 `/opt/homebrew/bin/agy`，非 Homebrew Caskroom symlink）；官方 release artifact hash 未查證 |
| 用途 | 被 `ai-refresh` 盤點、更新與於閒置狀態下以明確 conversation ID 原位重啟 |
| 查證方式與日期 | 2026-12-16 唯讀核對 `--version`／`--help`／`help update` 與檔案屬性；2026-12-17 實機唯讀盤點確認磁碟版本 `1.5.32`，通過隔離 `tmux`／`iTerm2` 替身驗收，並完成真實專用對話兩輪隨機碼明確 ID 原位續接驗收（測試終端與暫存已清理，保留歷史）；**未執行真實更新、未驗證 Linux 實機行為** |

### 官方文件

- 本機 CLI 內建說明：`agy --help`、`agy help update`。

### 已核對契約與限制

- **版本輸出格式**：`agy --version` 輸出純版本號（本機為 `1.5.32`）。
- **明確續接介面**：
  - `--conversation`（別名 `-r`、`--resume`）：依明確 conversation ID 續接既有對話。
  - 另提供 `-c`／`--continue`，但 `ai-refresh` **禁止使用 `--continue` 取代明確 ID**。
- **保留參數**：支援 `--model`、`--mode`（`accept-edits`、`auto`、`plan`）、`--effort`（`none|low|medium|high|xhigh|max`）、`--agent`、`--project`、`--add-dir`、`--sandbox`、`--settings`、`--dangerously-skip-permissions`；需過濾一次性模式參數（`-p`/`--print`/`--prompt`、`-i`/`--prompt-interactive`）。
- **更新介面與復原限制**：
  - 提供子命令 `agy update`（`agy help update` 確認存在，無額外旗標）。
  - 因 `/opt/homebrew/bin/agy` 為單一獨立執行檔，原地更新後舊版 binary 可能不再保留於磁碟；若新版啟動失敗無法自動回滾舊檔，須依 `ENG-07` 保留 shell 並輸出手動復原指令。
- **未驗證風險**：
  - 直接執行 `agy`（未帶 `--conversation`/`--resume`/`-r`）時，行程 `argv` 不含 conversation ID；目前尚未驗證安全唯一的 PID → conversation ID 反查方式，實作須保守標記 `SkipMissingConversationId`。
  - 已於禁止升級前提下完成真實專用對話兩輪隨機碼明確 ID 續接驗收；尚未執行真實套件升級。

### 適用 Patch

無。

## 基本使用方式

```sh
agy --version
agy --help
agy --conversation <CONVERSATION_ID>
```
