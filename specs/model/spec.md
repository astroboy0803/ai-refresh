# Model 領域模型規格

## 摘要

定義 `ai-refresh` 共用領域型別、安全狀態列舉、跳過／失敗原因碼與結構化報告資料契約（`src/model.rs`）。

## 職責與邊界

本目標負責：

- 定義 `ToolKind`、`HostKind`、`RunMode`、`SessionState`、`InstanceAction`、`SkipReason`、`DiscoveredInstance`、`RestartSnapshot`、`ToolVersionSummary`、`InstanceOutcome`、`ReportCounts`、`RefreshReport` 等核心資料結構。
- 提供可序列化的 JSON 欄位命名契約（`snake_case`）與穩定排序鍵，確保輸出與測試比對具備確定性。
- 提供 `RefreshReport::recompute_counts` 與安全判定輔助方法（例如 `SessionState::is_safe_to_restart()`、`InstanceAction::is_failure()`）。

本目標不負責：

- 任何外部 I/O、系統呼叫、終端機互動或行程查詢。

## 使用情境

| 使用者或呼叫端 | 使用時機 | 要完成的結果 |
|---|---|---|
| `host`、`tool`、`engine`、`cli` 模組 | 跨模組交換盤點資訊、狀態判定與最終報告 | 共用一致、強型別、可序列化的資料契約 |

## 依賴與前置條件

| 依賴或條件 | 用途 | 無法使用時的結果 |
|---|---|---|
| `serde`（[dependencies/serde.md](../../dependencies/serde.md)） | 派生 `Serialize`／`Deserialize` | 編譯期依賴 |

## 引用方式

| 項目 | 內容 |
|---|---|
| 封裝形式 | Rust 模組 `ai_refresh::model` |
| 加入方式 | `src/lib.rs` 匯出 `pub mod model;` |
| 引用方式 | `use ai_refresh::model::*;`；用法範例見 [examples.md](examples.md) |

## 公開介面

### 公開項目摘要

| 名稱 | 類型 | 用途 | 對應規格 | 必要內部流程 |
|---|---|---|---|---|
| `ToolKind` | `enum` | 識別 `Codex`、`Claude`、`Agy` | `MOD-01` | 無 |
| `SessionState` | `enum` | 表示 `Idle`、`Busy`、`AwaitingApproval`、`Unknown` | `MOD-02` | 無 |
| `RefreshReport` | `struct` | 統一盤點、預演與執行報告契約 | `MOD-03` | 無 |

## 資料契約

### 核心列舉

| 型別 | 變體與 JSON 值 | 說明 |
|---|---|---|
| `ToolKind` | `Codex` (`codex`)、`Claude` (`claude`)、`Agy` (`agy`) | 支援的三種 AI CLI 工具 |
| `HostKind` | `Tmux` (`tmux`)、`Iterm2` (`iterm2`) | 支援的終端機宿主類型 |
| `RunMode` | `Status` (`status`)、`DryRun` (`dry_run`)、`Refresh` (`refresh`)、`RefreshWait` (`refresh_wait`) | CLI 運作模式 |
| `SessionState` | `Idle` (`idle`)、`Busy` (`busy`)、`AwaitingApproval` (`awaiting_approval`)、`Unknown` (`unknown`) | 實例目前安全狀態 |
| `SkipReason` | `Caller`、`UpToDate`、`NotIdle`、`WaitTimeout`、`MissingConversationId`、`MissingCwd`、`ToolUpdateFailed`、`Exited`、`Unsupported` | 安全略過之明確原因 |
| `InstanceAction` | `Inspected`、`WouldRestart`、`RestartedVerified`、`RecoveredToPreviousVersion`、`Skipped(SkipReason)`、`FailedExitTimeout`、`FailedVerification`（JSON 採 `tag = "action", content = "reason"`） | 每個實例的最終處置結果 |

### `RestartSnapshot`

| 欄位 | 型別 | 必要性 | 限制 | 說明 |
|---|---|---|---|---|
| `tool` | `ToolKind` | 必要 | 無 | 目標工具 |
| `host` | `HostKind` | 必要 | 無 | 終端機宿主 |
| `target_id` | `String` | 必要 | 非空 | `tmux` pane ID（如 `%3`）或 `iTerm2` session ID |
| `old_pid` | `u32` | 必要 | `> 0` | 重啟前主行程 PID |
| `old_binary_path` | `Option<String>` | 選填 | 實體路徑 | 重啟前執行檔 realpath，供驗證與必要復原 |
| `old_version` | `Option<String>` | 選填 | 版本字串 | 重啟前工具版本 |
| `cwd` | `String` | 必要 | 絕對路徑 | 原工作目錄 |
| `conversation_id` | `String` | 必要 | 非空 | 已驗證之明確對話 ID |
| `preserved_args` | `Vec<String>` | 必要 | 可為空 | 過濾後保留之安全啟動參數 |
| `relaunch_command` | `String` | 必要 | 非空 | 完整原位重啟 shell 命令（含 `cd --` 轉義） |
| `manual_recovery_command` | `String` | 必要 | 非空 | 供人工複製貼上的安全復原指令 |

### `RefreshRequest`

| 欄位 | 型別 | 必要性 | 限制 | 說明 |
|---|---|---|---|---|
| `mode` | `RunMode` | 必要 | 無 | 運作模式（`Status`／`DryRun`／`Refresh`／`RefreshWait`） |
| `target_tools` | `Vec<ToolKind>` | 必要 | 空陣列視為全部工具 | 指定處理之目標工具清單 |
| `wait_timeout` | `u64` | 必要 | 引擎上限 `3600` 秒 | `--wait` 最長等待秒數 |
| `protect_pane` | `Option<String>` | 選填 | 格式 `%NUMBER` | 明確指定排除之 `tmux` AI pane；供脫離終端機呼叫無法自動辨識呼叫者時使用 |
| `reload` | `bool` | 選填（預設 `false`） | 與 `Status` 互斥 | 主動同版原位重啟續接模式，不執行任何工具升級（支援 `DryRun`、`Refresh`、`RefreshWait`） |
| `status_timeout` | `Option<u64>` | 選填（`Status` 預設 `30` 秒） | 正整數 | `--status` 總盤點逾時秒數；逾時保留部分結果並跳過未確認節點 |

> **JSON 向後相容原則（v0.2.0）**：`RefreshReport`（`schema_version: 1`）既有欄位名稱、型別與語意維持不變；若新增展示位置（如 `tmux` `session:window.pane`）或耗時等欄位，須採向後相容之選填／附加欄位，不得破壞既有消費端解析。

## 行為規格

### 公開行為

#### MOD-01：工具識別與排序穩定性

適用條件：

- 任意 `ToolKind` 與 `DiscoveredInstance` 集合。

輸入或觸發：

- 轉換名稱、排序報告清單。

行為規則：

- `ToolKind::all()` 固定回傳 `[Codex, Claude, Agy]`。
- `InstanceOutcome` 排序鍵固定為 `(host, target_id, pid)`，確保相同輸入在不同執行次數下輸出順序完全一致。

輸出與副作用：

- 純記憶體資料運算，無外部副作用。

失敗或禁止行為：

- 不得產生未定義或大小寫不一致的 JSON 枚舉值。

#### MOD-02：保守安全狀態判定輔助

適用條件：

- 對任意 `SessionState` 呼叫 `is_safe_to_restart()` 或 `is_waitable()`。

輸入或觸發：

- 狀態檢查方法呼叫。

行為規則：

- `is_safe_to_restart()` 僅對 `SessionState::Idle` 回傳 `true`；對 `Busy`、`AwaitingApproval`、`Unknown` 一律回傳 `false`。
- `is_waitable()` 僅對 `SessionState::Busy` 回傳 `true`；對 `Idle`、`AwaitingApproval`、`Unknown` 一律回傳 `false`。

輸出與副作用：

- 回傳布林值，無副作用。

失敗或禁止行為：

- 禁止將 `AwaitingApproval` 或 `Unknown` 視為可重啟或可等待。

#### MOD-03：報告計數一致性與 JSON 序列化

適用條件：

- 建構完成 `RefreshReport` 並執行 `recompute_counts()`。

輸入或觸發：

- `RefreshReport::recompute_counts()`。

行為規則：

- `schema_version` 固定為 `1`。
- `summary.total` 等於 `instances.len()`。
- `summary.restarted` 計數 `RestartedVerified`。
- `summary.recovered` 計數 `RecoveredToPreviousVersion`。
- `summary.skipped` 計數所有 `Skipped(_)`。
- `summary.failed` 計數 `FailedExitTimeout` 與 `FailedVerification`。

輸出與副作用：

- 更新 `report.summary`。

失敗或禁止行為：

- 不得遺漏任何 `InstanceAction` 變體導致計數總和與實例數不符（在 `refresh`/`refresh_wait` 模式下 `restarted + recovered + skipped + failed == total`）。

## 實作設計

### 實作位置與執行平台

| 項目 | 內容 |
|---|---|
| 程式位置 | `src/model.rs` |
| 執行平台與必要能力 | 純 Rust，無作業系統相依 |
