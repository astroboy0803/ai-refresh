# tmux

## 基本資訊

| 項目 | 內容 |
|---|---|
| 類別 | 外部終端機宿主 |
| 精確版本與來源 | 本機 macOS 實測唯讀版本 `tmux 3.8a`（`/opt/homebrew/bin/tmux`）；Linux 平台版本未查證 |
| 用途 | 在 macOS 與 Linux 上列舉 panes、擷取可見畫面文字與向指定 pane 原位送出按鍵／命令 |
| 查證方式與日期 | 2026-12-16 唯讀核對版本；2026-12-17 於 macOS 實機完成唯讀盤點（21 實例）與獨立 socket 隔離 `tmux` 受控驗收（`tests/isolated.rs::isolated_terminals` 通過：三工具替身原位重啟、等待、草稿、授權、失敗復原與呼叫者／`--protect-pane` 保護）；**尚未執行 Linux 實機驗證** |

### 官方文件

- tmux 官方手冊：`man tmux`（`list-panes`、`capture-pane`、`send-keys`）。

### 已核對契約與限制

- **環境變數**：在 `tmux` pane 內執行的行程會繼承 `TMUX_PANE`（例如 `%0`），可作為呼叫者排除依據之一，但使用者可能手動覆寫或清除，故不可作為唯一依據。
- **唯讀查詢**：`tmux list-panes -a -F ...` 與 `tmux capture-pane -p -t <pane_id> -S -50` 為唯讀操作；無執行中 server 時會回傳非零與 `no server running` 類錯誤訊息。
- **按鍵送出安全**：送出文字命令須使用 `send-keys -l -- <text>`（literal mode）再單獨送出 `Enter`，避免字串中含 `Enter`、`Space`、`Escape` 被當作特殊鍵名解譯。
- **未驗證限制**：
  - Alternate screen 模式下部分 TUI 應用程式（如全螢幕模式）之 `capture-pane` 輸出可能與一般緩衝區不同；實作在無法正面辨識閒置提示時一律降級為 `Unknown`。
  - 多 `tmux` socket（自訂 `-L`／`-S`）預設只查詢當前環境 `TMUX` 指向或預設 socket；跨自訂 socket 管理不在本輪範圍。
  - macOS 隔離 `tmux`（獨立 socket）已完成替身原位重啟與安全矩陣驗收；尚未對真實 AI CLI 執行真實升級或真實對話續聊。
  - Linux 實機驗證待 P4。

### 適用 Patch

無。

## 基本使用方式

```sh
tmux -V
tmux list-panes -a -F "#{pane_id}\t#{pane_tty}\t#{pane_pid}\t#{pane_current_path}"
```
