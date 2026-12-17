# CLI 使用範例

## 使用原則

- 以下命令假設 `ai-refresh` 已安裝於 `PATH`。
- 建議首次使用或於多視窗作業前先執行 `--status` 或 `--dry-run` 確認盤點結果。

## 盤點與預演

### 唯讀盤點所有工具與實例狀態

說明：

零副作用檢視本機所有 `tmux` 與 macOS 直連 `iTerm2` 中的 `codex`、`claude`、`agy` 版本與安全狀態。

規格依據：

- `CLI-01`、`CLI-02`、`CLI-04`

前置條件：

- 無；即使未啟動 `tmux` 或 `iTerm2` 亦可安全執行。

操作方式：

```bash
ai-refresh --status
ai-refresh codex --status --format json
```

預期結果：

- 輸出各工具目前版本與所有實例之宿主、狀態與呼叫者標記，結束碼 `0`，不觸碰任何行程。

### 預演批次更新與預計重啟清單

說明：

確認哪些實例具備明確對話 ID 且為 `Idle`，可於正式執行時安全重啟。

規格依據：

- `CLI-04`

前置條件：

- 無。

操作方式：

```bash
ai-refresh --dry-run
```

預期結果：

- 列出每個實例之預計處置（`WouldRestart` 或具體略過原因），結束碼 `0`，不執行更新亦不送出鍵盤輸入。

## 批次更新與受控原位重啟

### 更新全部工具並僅重啟確定閒置且版本變更的實例

說明：

批次升級 `codex`、`claude`、`agy`，自動排除呼叫者與非閒置實例。

規格依據：

- `CLI-01`、`CLI-03`

前置條件：

- 目標實例已具備明確對話 ID 與有效 `cwd`。

操作方式：

```bash
ai-refresh
```

預期結果：

- 僅對確定 `Idle` 且版本變更之實例原位重啟並驗證；若所有目標成功回傳 `0`，若有需更新實例被安全略過則回傳 `10`。

### 等待忙碌實例完成後再原位重啟

說明：

針對 `codex` 執行更新，若實例忙碌則最多等待 600 秒至其轉為 `Idle`。

規格依據：

- `CLI-01`、`CLI-03`

前置條件：

- 實例目前為 `Busy`（注意：`AwaitingApproval` 與 `Unknown` 不會等待）。

操作方式：

```bash
ai-refresh codex --wait --wait-timeout 600
```

預期結果：

- 在 600 秒內轉為 `Idle` 者完成原位重啟並驗證；逾時仍忙碌者安全略過不動。

### 從脫離終端機的環境（如背景代理）以 `--protect-pane` 明確排除自身 pane

說明：

當 `ai-refresh` 由脫離終端機的代理或背景程序呼叫，無法透過 PID 祖先鏈、`$TMUX_PANE`、`$ITERM_SESSION_ID` 或 TTY 自動辨識呼叫者自身（`caller=0`）時，正式更新會主動拒絕執行以防誤觸自身。須先以 `--status` 確認受保護的 `tmux` pane 編號，再以 `--protect-pane %NUMBER` 明確指定排除目標。

規格依據：

- `CLI-01`、`CLI-03`、`ENG-01`

前置條件：

- 目標 pane 為盤點結果中唯一存在的 `tmux` AI CLI 實例，且格式為 `%` 後接純 ASCII 數字（例如 `%3`）。

操作方式：

```bash
# 先以唯讀或預演確認保護目標（無法自動定位呼叫者時會於 warnings 提示）
ai-refresh --dry-run --protect-pane %3

# 正式更新並保護指定 pane（該 pane 固定標記 Skipped(Caller)）
ai-refresh --protect-pane %3
ai-refresh codex --protect-pane %3 --wait --wait-timeout 600
```

預期結果：

- `--protect-pane %3` 對應的 `tmux` 實例固定標記 `Skipped(Caller)` 且零送鍵。
- 若正式更新未提供 `--protect-pane` 且無法自動辨識呼叫者，或指定的 `%NUMBER` 不存在／模糊，引擎拒絕執行並以結束碼 `1` 結束（`stderr` 輸出明確錯誤，零更新、零送鍵）。
- 若 `--protect-pane` 格式不符 `%NUMBER`（例如 `3`、`%`、`%abc`），參數解析階段即拒絕並回傳結束碼 `2`。
