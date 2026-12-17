# iTerm2（AppleScript / `osascript`）

## 基本資訊

| 項目 | 內容 |
|---|---|
| 類別 | 外部終端機宿主（僅限 macOS 直連） |
| 精確版本與來源 | 本機 `/Applications/iTerm.app`（搭配 `/usr/bin/osascript`）；精確版本字串與實機動態執行未查證 |
| 用途 | 在 macOS 上探索未使用 `tmux` 之原生 `iTerm2` sessions、擷取 `contents` 與執行 `write` |
| 查證方式與日期 | 2026-12-16 以唯讀 `sdef /Applications/iTerm.app` 核對字典；2026-12-17 於 macOS 實機透過 `osascript` 完成唯讀盤點（確認需以 `unique ID` 查詢、內嵌 `tmux` session 正確去重、無額外直連實例）與隔離 `iTerm2` 視窗三工具替身原位重啟驗收（`tests/isolated.rs::isolated_iterm` 通過；曾出現一次安全跳過後重跑通過，原因未重現） |

### 官方文件

- 本機 AppleScript 字典：`sdef /Applications/iTerm.app`。

### 已核對契約與限制

- **已核對 `session` 類別屬性（`sdef`）**：
  - `unique ID`（`text`, read-only）：session 唯一識別碼，實機查證確認 AppleScript 查詢須使用 `get unique ID of s`（而非 `id of s`），可與環境變數 `ITERM_SESSION_ID`（完整值或冒號後 UUID）交叉比對以排除呼叫者。
  - `tty`（`text`, read-only）：對應之 TTY 裝置路徑，可與 `ProcessInspector` 關聯行程樹並排除內嵌 `tmux` client。
  - `contents` / `text`（`text`, read-only）：目前可見畫面文字，供保守狀態判定使用。
  - `is processing`（`boolean`, read-only）與 `is at shell prompt`（`boolean`, read-only）：其中 `is at shell prompt` 依賴使用者是否啟用 iTerm2 Shell Integration，**不可假設必然可用**。
  - `write` 命令：可向指定 session 寫入文字。
- **macOS 權限與限制**：
  - 透過 `osascript` 查詢或控制 `iTerm2` 需取得 macOS「系統設定 → 隱私權與安全性 → 自動化（Automation）」權限；若遭拒會回傳錯誤碼 `-1743`，實作須優雅降級回報 warning。
  - 執行查詢前須先檢查 `System Events` 或應用程式行程是否執行中，避免 `tell application "iTerm2"` 在未開啟時自動喚起視窗。
  - **禁止管理內嵌 `tmux` session**：凡 session TTY 上執行 `tmux` client 者，必須略過並交由 `TmuxHost` 逐 pane 管理。
  - 已完成 macOS 實機唯讀 `osascript` 查詢與隔離 `iTerm2` 視窗三工具替身 `write text` 原位重啟驗證（`tests/isolated.rs::isolated_iterm` 通過）；惟實測期間曾發生一次安全跳過後重跑通過（原因未重現），且尚未對真實 AI CLI 執行真實升級或真實對話續聊。

### 適用 Patch

無。

## 基本使用方式

```sh
sdef /Applications/iTerm.app | grep -E 'class name="session"|property name='
```
