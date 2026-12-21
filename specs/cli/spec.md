# CLI 規格

## 摘要

定義 `ai-refresh` 命令列入口（`src/cli.rs`、`src/lib.rs`、`src/main.rs`）的公開介面、參數驗證、輸出格式、敏感資訊遮蔽與穩定語意結束碼。

## 職責與邊界

本目標負責：

- 解析 `ai-refresh [codex|claude|agy] [--protect-pane %NUMBER] [--status [--timeout <secs>]] [--dry-run] [--reload] [--wait] [--wait-timeout <secs>] [--format text|json] [--verbose | --quiet]` 參數並驗證格式、互斥與數值邊界。
- 將解析後的執行請求委派給 `engine` 模組（[specs/engine/spec.md](../engine/spec.md)）。
- 將 `RefreshReport` 格式化為人類可讀純文字（`text`）或機器可讀 JSON（`json`）輸出至 `stdout`，將診斷錯誤輸出至 `stderr`。
- 將引擎結果對應至穩定語意結束碼。

本目標不負責：

- 直接呼叫 `tmux`、`osascript`、`ps` 或目標工具執行檔（由 `host` 與 `tool` 負責）。
- 實作盤點、更新、輪詢或復原流程（由 `engine` 負責）。

## 使用情境

| 使用者或呼叫端 | 使用時機 | 要完成的結果 |
|---|---|---|
| 開發者 | 想先檢視各終端機的 AI CLI 版本與閒置狀態 | 執行 `ai-refresh --status` 或 `ai-refresh codex --status`，零副作用取得完整盤點表 |
| 開發者 | 想預覽即將更新與重啟的清單 | 執行 `ai-refresh --dry-run`，零副作用確認哪些實例會重啟、哪些會略過及原因 |
| 開發者 | 想批次更新並重啟全部閒置對話 | 執行 `ai-refresh` 或 `ai-refresh claude`，僅重啟確定閒置且版本變更的實例 |
| 開發者 | 希望等待忙碌中的實例完成本輪後再重啟 | 執行 `ai-refresh --wait` 或 `ai-refresh codex --wait --wait-timeout 600` |
| 自動化腳本 / AI Agent | 需要結構化解析盤點或執行結果 | 加上 `--format json`，依 JSON schema 與穩定結束碼判定結果 |

## 依賴與前置條件

| 依賴或條件 | 用途 | 無法使用時的結果 |
|---|---|---|
| `clap`（[dependencies/clap.md](../../dependencies/clap.md)） | CLI 參數解析與說明產生 | 編譯期依賴；參數錯誤時回傳結束碼 `2` |
| `serde` / `serde_json`（[dependencies/serde.md](../../dependencies/serde.md)） | `--format json` 序列化 | 編譯期依賴 |
| `engine` 模組（[specs/engine/spec.md](../engine/spec.md)） | 執行盤點、預演與更新重啟流程 | 錯誤轉換為對應穩定結束碼並寫入 `stderr` |

## 引用方式

| 項目 | 內容 |
|---|---|
| 封裝形式 | 單一 Rust binary（`ai-refresh`）與 library 入口（`ai_refresh::cli::run_with_args`） |
| 加入方式 | 由 `src/main.rs` 呼叫 `ai_refresh::cli::run`（位於 `src/cli.rs`） |
| 引用方式 | 命令列直接呼叫 `ai-refresh`，或於測試透過 `run_with_args` 注入自訂執行閉包與輸出緩衝區；用法範例見 [examples.md](examples.md) |

## 公開介面

### 公開項目摘要

| 名稱 | 類型 | 用途 | 對應規格 | 必要內部流程 |
|---|---|---|---|---|
| `ai-refresh` | 命令列入口 | 盤點、預演或批次更新重啟 AI CLI 實例 | `CLI-01`、`CLI-02`、`CLI-03`、`CLI-04` | 無 |
| `run_with_args` | 公開函式 | 可測試的 CLI 主入口，接收參數與可注入引擎 | `CLI-01`、`CLI-02`、`CLI-03`、`CLI-04` | 無 |

### `ai-refresh [TOOL] [OPTIONS]`

單一指令入口，不設額外巢狀子命令，以選填位置參數指定目標工具、以旗標切換運作模式。

對應規格：

- `CLI-01`、`CLI-02`、`CLI-03`、`CLI-04`

#### 輸入

| 名稱 | 型別 | 必要性 | 預設值 | 限制與說明 |
|---|---|---|---|---|
| `tool` | `Option<ToolKind>` | 選填 | 全部（`codex`、`claude`、`agy`） | 僅接受 `codex`、`claude`、`agy`（區分大小寫，小寫）；其餘值回傳結束碼 `2` |
| `--protect-pane` | `Option<String>` | 選填（無法自動辨識呼叫者時正式更新必填） | `None` | 明確排除指定的 `tmux` AI pane；格式須為 `%` 後接 1 位以上 ASCII 數字（如 `%3`），格式不符回傳結束碼 `2`。當程式從脫離終端機的環境（例如背景代理）執行且無法自動定位呼叫者時，正式更新未指定此旗標或目標不存在／模糊會由引擎拒絕並回傳結束碼 `1` |
| `--status` | `bool` | 選填 | `false` | 純唯讀盤點模式；與 `--dry-run`、`--reload`、`--wait`、`--wait-timeout` 互斥 |
| `--timeout` | `u64`（秒） | 選填（僅限 `--status`） | `30`（`--status` 預設） | 總盤點逾時秒數（正整數，例如 `1..=3600`）；僅可搭配 `--status` 使用，未搭配 `--status` 或越界回傳結束碼 `2` |
| `--dry-run` | `bool` | 選填 | `false` | 非破壞性預演模式；可搭配 `--reload`（`--dry-run --reload`），與 `--status`、`--timeout`、`--wait`、`--wait-timeout` 互斥 |
| `--reload` | `bool` | 選填 | `false` | 主動同版原位重啟續接模式，**不執行任何工具或套件升級**；可搭配 `--dry-run`、`--wait`、`--protect-pane`，與 `--status`、`--timeout` 互斥 |
| `--wait` | `bool` | 選填 | `false` | 輪詢等待 `Busy` 實例轉為 `Idle` 後重啟（可搭配正式更新或 `--reload`）；與 `--status`、`--dry-run` 互斥 |
| `--wait-timeout` | `u64`（秒） | 選填 | `300` | 僅可搭配 `--wait` 使用；允許範圍 `1..=3600`；超出範圍或未搭配 `--wait` 時回傳結束碼 `2` |
| `--format` | `OutputFormat` | 選填 | `text` | 僅接受 `text` 或 `json`；`json` 維持既有 `schema_version: 1` 向後相容契約且不受進度輸出污染 |
| `--verbose` | `bool` | 選填 | `false` | 輸出額外診斷資訊（詳細略過原因、階段／逾時警告與耗時細節）；與 `--quiet` 互斥 |
| `--quiet` | `bool` | 選填 | `false` | 關閉互動進度列與非必要輔助資訊，僅顯示最終精簡結果；與 `--verbose` 互斥 |
| `-h`, `--help` | `bool` | 選填 | `false` | 顯示說明並以結束碼 `0` 結束 |
| `-V`, `--version` | `bool` | 選填 | `false` | 顯示 `ai-refresh` 版本並以結束碼 `0` 結束 |

#### 輸出

| 型別或結果 | 說明 |
|---|---|
| `stdout` | `text`（對齊摘要表＋逐項明細＋復原指引）或 `json`（單一合法 JSON 物件，對應 `RefreshReport`） |
| `stderr` | 參數錯誤、鎖衝突或系統診斷訊息（已遮蔽敏感內容） |
| 結束碼 | 見「錯誤與失敗行為」之穩定語意結束碼表 |

#### 失敗

| 情境 | 穩定錯誤或結果 |
|---|---|
| 未知工具名稱、無效旗標、互斥旗標同時出現、`--wait-timeout` 越界或未搭配 `--wait` | 寫入錯誤說明至 `stderr`，回傳結束碼 `2` |
| 鎖衝突、更新失敗、部分略過、驗證或復原失敗、系統錯誤 | 依「錯誤與失敗行為」回傳對應非零結束碼 |

## 資料契約

### JSON 輸出契約（`RefreshReport`）

| 欄位 | 型別 | 必要性 | 限制 | 說明 |
|---|---|---|---|---|
| `schema_version` | `u32` | 必要 | 固定為 `1` | 輸出結構版本號 |
| `mode` | `string` | 必要 | `status` / `dry_run` / `refresh` / `refresh_wait` | 本次運作模式 |
| `target_tools` | `array<string>` | 必要 | `codex`、`claude`、`agy` 之子集 | 本次篩選的目標工具清單 |
| `tools` | `array<ToolVersionSummary>` | 必要 | 依工具排序 | 各工具更新前後版本、安裝路徑與更新結果 |
| `instances` | `array<InstanceOutcome>` | 必要 | 依宿主與目標 ID 穩定排序 | 每個偵測到實例的盤點資訊、狀態、處置、驗證與復原結果 |
| `summary` | `ReportCounts` | 必要 | 非負整數計數 | `total`、`restarted`、`skipped`、`failed`、`recovered` |
| `warnings` | `array<string>` | 必要 | 可為空陣列 | 環境限制或降級警告（例如 `iTerm2` 權限不足、`tmux` 未啟動） |

## 行為規格

### 公開行為

#### CLI-01：參數解析與互斥驗證

適用條件：

- 任意命令列呼叫。

輸入或觸發：

- 命令列參數陣列。

行為規則：

- 解析位置參數 `tool` 與旗標 `--protect-pane`、`--status`、`--timeout`、`--dry-run`、`--reload`、`--wait`、`--wait-timeout`、`--format`、`--verbose`、`--quiet`、`--help`/`-h`、`--version`/`-V`。
- 收到 `--help`/`-h` 或 `--version`/`-V` 時，直接將說明或版本輸出至 `stdout` 並以結束碼 `0` 退出（`stderr` 為空，不觸發任何宿主探索）。
- 若同時指定以下任一衝突組合，立即拒絕執行：
  - `--status` 與 `--dry-run`、`--reload`、`--wait` 或 `--wait-timeout`
  - `--dry-run` 與 `--wait` 或 `--wait-timeout`（注意：**允許 `--dry-run --reload`**）
  - `--verbose` 與 `--quiet`
  - 指定 `--timeout` 但未指定 `--status`
  - 指定 `--wait-timeout` 但未指定 `--wait`
- 若 `--wait-timeout` 為 `0` 或大於 `3600`，或 `--timeout` 為 `0`（或超出允許範圍），立即拒絕執行。

輸出與副作用：

- 合法輸入轉交 `engine` 執行；非法輸入不觸發任何宿主查詢、鎖取得或工具更新。

失敗或禁止行為：

- 非法參數一律輸出清楚錯誤訊息至 `stderr`（`stdout` 為空）並回傳結束碼 `2`。

#### CLI-02：純文字與 JSON 格式化輸出

適用條件：

- `engine` 回傳 `RefreshReport`。

輸入或觸發：

- `--format text`（預設）或 `--format json`。

行為規則：

- `text` 模式預設以清楚的台灣繁體中文表格呈現：
  1. 運作模式與各目標工具版本對照（磁碟安裝版本與實際執行版本）。
  2. 每個偵測實例的終端機位置（`tmux` 顯示 `session:window.pane` 如 `work:1.0`；`iTerm2` 顯示對應識別）、工具、實際版本、安裝版本、安全狀態（閒置／忙碌／待授權／未知）與處置結果。
  3. 結尾摘要計數與總耗時（如盤點／執行經過秒數）。
  4. 凡驗證失敗或需人工介入者，明確印出已轉義的手動復原指令（`cd -- <cwd> && <cmd>`）。
- **詳細度控制**：
  - `--verbose`：額外印出診斷明細（略過原因、各階段／逾時警告與補充資訊）。
  - `--quiet`：關閉互動進度列與非必要輔助文字，只輸出最終精簡結果（致命錯誤仍寫入 `stderr`）。
- **互動進度顯示（`stderr`）**：
  - 僅在 `--format text`、`stderr` 為互動式 TTY 且未指定 `--quiet` 時啟用。
  - 啟動後立即於 `stderr` 顯示目前階段名稱與經過秒數，阻塞期間每秒刷新（原地覆寫且於窄終端寬度下避免換行殘留），輸出最終結果或程序退出前必須清除進度列不留殘影。
  - `--format json`、`--quiet` 或非 TTY `stderr`（例如重導向／管線）一律**禁止輸出任何進度列**。
- **窄窗與逾時輸出表現**：
  - 窄窗狀態下若目標工具提示列或 footer 折行／截斷而無法完整匹配，狀態欄維持 fail-closed 標示為未知（`Unknown`），不誤導為可安全重啟。
  - `--status --timeout` 發生總盤點逾時時，仍輸出已完成確認之部分表格與摘要，並將逾時與跳過未確認節點資訊清楚寫入 `warnings`。
- `json` 模式必須輸出單一合法 JSON 物件至 `stdout`，維持既有 `schema_version: 1` 欄位與型別完全向後相容，絕不混入進度列或非 JSON 雜訊文字。
- 所有輸出不得包含真實對話正文、完整終端機捲動歷史或憑證／token 字串。

輸出與副作用：

- 寫入 `stdout`，無檔案寫入副作用。

失敗或禁止行為：

- 禁止將診斷日誌混寫至 `stdout` 破壞 JSON 解析。

#### CLI-03：穩定語意結束碼映射

適用條件：

- 執行完成或發生錯誤。

輸入或觸發：

- `engine` 執行結果或錯誤。

行為規則：

- 依以下優先順序決定結束碼（由高至低）：
  1. 參數錯誤 → `2`
  2. 鎖衝突（`LOCK_BUSY`） → `15`
  3. 至少一項實例重啟後驗證失敗、退出逾時，或雖自動復原至舊版但新版升級異常（`summary.failed > 0 || summary.recovered > 0`） → `12`
  4. 至少一項目標工具更新指令失敗 → `11`
  5. 一般系統／I/O／宿主不可用致命錯誤 → `1`
  6. 正式執行或 `--wait` 模式下，無上述錯誤，但存在符合「版本已變更且非呼叫者」卻因狀態非 `Idle`、等待逾時或缺少明確對話 ID 而略過的實例 → `10`（部分完成）
  7. `--status`、`--dry-run` 完成，或正式執行所有需重啟實例均已成功驗證（含無任何實例需重啟） → `0`

輸出與副作用：

- 程序以對應結束碼退出。

失敗或禁止行為：

- 不得將驗證失敗或更新失敗靜默回傳結束碼 `0`。

#### CLI-04：零副作用唯讀保證（`--status` 與 `--dry-run`）

適用條件：

- 使用者指定 `--status` 或 `--dry-run`。

輸入或觸發：

- 執行 `ai-refresh --status` 或 `ai-refresh --dry-run`。

行為規則：

- 傳遞唯讀模式旗標至 `engine`，嚴格禁止觸發工具更新、鍵盤送字、行程訊號或檔案鎖寫入。

輸出與副作用：

- 僅輸出報告至 `stdout`。

失敗或禁止行為：

- 禁止對任何終端機、行程或套件管理員產生變更。

## 錯誤與失敗行為

| 情境 | 穩定錯誤或結果 | 必要資料 | 副作用與禁止行為 |
|---|---|---|---|
| CLI 參數錯誤／互斥／超界 | 結束碼 `2` | `stderr` 錯誤原因與正確用法提示 | 零外部呼叫、零鎖定 |
| 另一 `ai-refresh` 實例執行中 | 結束碼 `15`（`LOCK_BUSY`） | `stderr` 說明鎖檔案位置 | 不強制刪除鎖檔、不排隊 |
| 任一目標工具更新失敗 | 結束碼 `11` | `stdout` 報告含失敗工具與原因、`stderr` 摘要 | 該工具實例一律不重啟 |
| 任一實例重啟驗證或復原失敗 | 結束碼 `12` | `stdout` 報告含脫敏診斷與手動復原指令 | 不關閉原 pane／分頁 |
| 部分需更新實例被安全略過 | 結束碼 `10` | `stdout` 報告明列每項略過原因 | 被略過實例保持原樣不動 |
| 預期外系統／I/O 錯誤 | 結束碼 `1` | `stderr` 錯誤摘要 | 釋放已取得之鎖 |

## 實作設計

### 實作位置與執行平台

| 項目 | 內容 |
|---|---|
| 程式位置 | `src/cli.rs`、`src/lib.rs`、`src/main.rs` |
| 執行平台與必要能力 | Rust（2021 edition）；macOS 與 Linux |

### 測試接點

| 要控制的條件 | 接點或替代介面 | 正式環境限制 |
|---|---|---|
| `engine` 執行與報告回傳 | `run_with_args(args, execute, &mut out, &mut err) -> i32` | 正式 `main.rs` 透過 `cli::run` 注入 `RefreshEngine::execute` 與標準輸出串流，不改變公開 CLI 契約 |
