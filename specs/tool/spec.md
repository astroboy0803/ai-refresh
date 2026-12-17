# Tool 工具適配器規格（Codex / Claude / agy）

## 摘要

定義 `Codex`、`Claude`、`agy` 三種 AI CLI 工具的統一適配器（`ToolAdapter` 與 `Adapter(ToolKind)`），涵蓋保守安全狀態分類（`Idle`／`Busy`／`AwaitingApproval`／`Unknown`）、嚴格白名單參數解析、明確對話 ID 驗證、續接命令重建、`/exit` 優雅退出序列與致命續接錯誤偵測（`src/tool.rs`）。版本查驗與更新執行由 `engine` 的 `UpdateExecutor`（`src/engine/update.rs`）負責。

## 職責與邊界

本目標負責：

- 查詢系統上 `codex`、`claude`、`agy` 的已安裝版本、執行檔 realpath 與安裝來源（獨立執行檔或套件管理員 symlink，例如 Homebrew Cask）。
- 執行對應工具之版本更新程序並回傳結構化更新結果。
- 結合行程資訊（活躍子行程）與終端機畫面擷取文字，保守分類實例為 `Idle`、`Busy`、`AwaitingApproval` 或 `Unknown`。
- 由執行中行程 `argv`（或未來經明確驗證之確定性來源）萃取唯一明確對話 ID；拒絕使用 `--continue` 或 `--last` 作為替代。
- 過濾並保留安全啟動參數，重建工具專屬的明確續接命令與優雅退出按鍵序列。

本目標不負責：

- 探索終端機視窗／pane 或發送按鍵（由 `host` 負責）。
- 編排批次更新、等待輪詢或失敗復原交易（由 `engine` 負責）。

## 使用情境

| 使用者或呼叫端 | 使用時機 | 要完成的結果 |
|---|---|---|
| `engine` 模組 | 盤點、更新、判定狀態與重建續接命令 | 透過 `ToolAdapter` 取得各工具一致且保守的行為 |

## 依賴與前置條件

| 依賴或條件 | 用途 | 無法使用時的結果 |
|---|---|---|
| `codex` CLI（[dependencies/codex-cli.md](../../dependencies/codex-cli.md)） | 版本查詢、更新、`codex resume <id>` 續接 | 未安裝時標記 `NotInstalled`，略過更新與重啟 |
| `claude` CLI（[dependencies/claude-code.md](../../dependencies/claude-code.md)） | 版本查詢、更新、`claude --resume <id>` 續接 | 未安裝時標記 `NotInstalled`，略過更新與重啟 |
| `agy` CLI（[dependencies/antigravity-cli.md](../../dependencies/antigravity-cli.md)） | 版本查詢、更新、`agy --conversation <id>` 續接 | 未安裝時標記 `NotInstalled`，略過更新與重啟 |

## 引用方式

| 項目 | 內容 |
|---|---|
| 封裝形式 | Rust 模組 `ai_refresh::tool` |
| 加入方式 | `src/lib.rs` 匯出 `pub mod tool;` |
| 引用方式 | 透過 `adapter_for(tool: ToolKind)` 取得實作 `ToolAdapter` 之適配器；用法範例見 [examples.md](examples.md) |

## 公開介面

### 公開項目摘要

| 名稱 | 類型 | 用途 | 對應規格 | 必要內部流程 |
|---|---|---|---|---|
| `ToolAdapter::probe_installed` | trait 方法 | 查詢工具已安裝版本、binary realpath 與安裝來源 | `TL-01` | 無 |
| `ToolAdapter::update` | trait 方法 | 執行工具更新程序 | `TL-02` | 無 |
| `ToolAdapter::classify_state` | trait 方法 | 結合子行程與畫面保守分類安全狀態 | `TL-03` | 「保守狀態分類優先序」 |
| `ToolAdapter::extract_conversation_id` | trait 方法 | 解析明確對話 ID（絕不使用 `--last`/`--continue`） | `TL-04` | 無 |
| `ToolAdapter::build_resume_command` | trait 方法 | 重建保留原參數與明確對話 ID 的原位重啟命令 | `TL-05` | 無 |
| `ToolAdapter::graceful_exit_sequence` | trait 方法 | 回傳工具專屬優雅退出按鍵序列 | `TL-06` | 無 |
| `ToolAdapter::in_place_restart_command` | trait 方法（規格新增，待實作） | 僅依官方 footer 明示判定是否可使用原位重啟命令（僅 `Claude` 的 `/restart`） | `TL-07` | 無 |

## 行為規格

### 公開行為

#### TL-01：已安裝版本與來源偵測

適用條件：

- 任何盤點、預演或更新前後階段。

輸入或觸發：

- `probe_installed(runner)`。

行為規則：

- 透過 `PATH` 尋找目標執行檔並解析 symlink `realpath`。
- 執行 `<tool> --version` 解析版本字串（例如 `codex-cli 0.178.0` → `0.178.0`、`2.1.348 (Claude Code)` → `2.1.348`、`1.5.32` → `1.5.32`）。
- 偵測安裝來源：若 `realpath` 位於 Homebrew Caskroom（`/opt/homebrew/Caskroom/` 或 `/usr/local/Caskroom/`），標記為 `InstallSource::HomebrewCask`；其餘標記為 `InstallSource::Direct`。

輸出與副作用：

- 回傳 `InstalledToolInfo`（版本、路徑、來源）；純唯讀。

失敗或禁止行為：

- 執行檔不存在時回傳 `None`（未安裝），不得拋出未預期崩潰。

#### TL-02：批次更新執行

適用條件：

- 僅於 `refresh` 或 `refresh_wait` 模式。

輸入或觸發：

- `update(runner, installed_info)`。

行為規則：

- 依工具與偵測到的安裝來源選擇已核對之更新方式：
  - `codex`：若為 `HomebrewCask` 且本機有 `brew`，執行 `brew upgrade --cask codex`（若使用者環境未採 Homebrew 則執行 `codex update`）。
  - `claude`：依 `claude update --help` 契約（「package-manager installs update through the package manager」），若為 `HomebrewCask` 則依對應 cask 執行 `brew upgrade --cask <cask_name>`；若為獨立安裝則執行 `claude update`。
  - `agy`：執行 `agy update`。
- **套件管理員白名單（位於 `src/engine/update.rs`）**：
  - 僅允許 `/opt/homebrew`、`/usr/local`、`/home/linuxbrew/.linuxbrew` 底下的 Homebrew Cask：`codex`、`claude-code`、`claude-code@latest` 執行 `<prefix>/bin/brew upgrade --cask <name>`；`agy`／`antigravity-cli` 與獨立執行檔執行 `<stable> update`。
  - 凡實體路徑位於 `/Cellar/`、`/node_modules/`、`/snap/`、`/nix/store/` 或未知 Cask 名稱，一律回傳 `unverified installation` 拒絕自動更新。

輸出與副作用：

- 回傳更新成功與否、退出碼與脫敏摘要。

失敗或禁止行為：

- 更新指令失敗時必須回傳明確失敗結果，通知 `engine` 略過該工具全部實例重啟。

#### TL-03：保守安全狀態分類（Fail-Closed）

適用條件：

- 任何狀態檢查或重啟前二次複核。

輸入或觸發：

- `classify_state(process_info, screen_text)`。

行為規則：

- 嚴格依下列優先順序判定（由高至低）：
  1. **無法讀取／空白畫面**：若 `screen_text` 為空或僅含空白字元 → `SessionState::Unknown`。
  2. **待人工授權優先（`AwaitingApproval`）**：若畫面尾部（最近 15 行）排除設定或既有核准字詞（`auto-approve`、`auto approve`、`approved`、`--approve-for-me`）後仍命中授權／確認／信任對話框特徵（例如 `Allow`, `Approve`, `Do you want to proceed`, `Trust this`, `Yes / No`, `[y/N]`, `Esc to cancel`, `Requires approval` 等） → `SessionState::AwaitingApproval`；若僅出現前述設定／既有核准字詞且未命中 `Busy`，於檢查 `Idle` 前保守降級為 `SessionState::Unknown`。
  3. **活躍子行程或忙碌特徵（`Busy`）**：
     - 若目標主行程底下存在活躍子行程（`active_child_pids` 非空，例如正在執行 shell 指令、建置、測試） → `SessionState::Busy`。
     - 若畫面尾部命中進行中特徵（例如 Braille spinner 字元 `⠋⠙⠹⠸⠼⠴⠦⠧⠇⠏`、`Working`、`Thinking`、`Running`、`Streaming`、`Esc to interrupt`、`ctrl+c to interrupt`） → `SessionState::Busy`。
  4. **正面確認閒置（`Idle`）**：唯有上述條件皆未命中，且符合以下任一條件（絕不跨過未辨識行回頭找舊提示符）：
     - 最後一行非空文字**精確等於**工具已知空提示符（`Codex`：`›` 或 `codex>`；`Claude`：`❯` 或 `claude>`；`Agy`：`agy>` 或 `❯`）。
     - 最後一行符合該工具已知狀態列（footer），且其緊鄰上方（允許間隔一條水平分隔線 `─`/`━`/`╌`/`═`/`-`）為對應空提示符（`Codex`：footer 結尾為 `← for agents · ? for shortcuts` 且模型為 `gpt-<digit>...`，上方為 `›`、`› Ask Codex to do anything` 或 `codex>`；`Claude`：footer 為 `? for shortcuts`，上方為 `❯` 或 `claude>`；`Agy`：footer 開頭為 `? for shortcuts auto · Gemini <model>`，緊接分隔線且上方為 `>`、`❯` 或 `agy>`）。
     - 若提示符帶有未送出草稿文字（如 `› draft`），一律不匹配 `Idle` 而落入 `Unknown`。
  5. **預設降級（`Unknown`）**：其餘任何無法正面辨識的畫面（含新版本未知版面、全螢幕選單、設定頁、錯誤頁） → `SessionState::Unknown`。

輸出與副作用：

- 純函式，回傳 `SessionState` 與簡短判定依據代碼（不含畫面原文）。

失敗或禁止行為：

- 禁止在無正面閒置證據時預設回傳 `Idle`。

#### TL-04：明確對話 ID 解析（禁止 `--last`/`--continue`）

適用條件：

- 盤點或準備重啟實例時。

輸入或觸發：

- `extract_conversation_id(argv, process_info)`。

行為規則：

- 優先由執行中行程 `argv` 解析明確對話 ID（支援兩段式與單段等號形式，且禁止重複提供 ID）：
  - `codex`：辨識 `codex resume [OPTIONS] <SESSION_ID>` 位置參數（排除 `--last`、`--all` 等旗標，且須為非空合法識別碼／UUID）。
  - `claude`：辨識 `--resume <ID>`、`--resume=<ID>`、`-r <ID>` 或 `--session-id <UUID>`（排除不帶值的 `--resume` 互動選單或 `--continue`/`-c`）。
  - `agy`：辨識 `--conversation <ID>`、`--conversation=<ID>`、`--resume <ID>`、`--resume=<ID>` 或 `-r <ID>`（排除 `--continue`/`-c`）。
- 若 `argv` 中不含明確對話 ID：
  - **禁止**改用 `--last` 或 `--continue`。
  - 在尚未具備經實機驗證之確定性「PID → 對話 ID」反查契約前，一律回傳 `None`（由 `engine` 標記 `SkipMissingConversationId`）。

輸出與副作用：

- 回傳 `Option<String>`；純唯讀。

失敗或禁止行為：

- 嚴禁以「該目錄最新對話檔」猜測對話 ID（多開同一專案時會嚴重錯接對話）。

#### TL-05：保留參數與續接命令重建

適用條件：

- 已取得明確對話 ID 與有效 `cwd`。

輸入或觸發：

- `build_resume_command(binary_path, original_argv, conversation_id, cwd)`。

行為規則：

- 移除舊的續接或一次性參數：`--continue`、`-c`、`--last`、舊的 `--resume`/`-r`/`--conversation`/`--session-id` 及其值、以及不可安全重播的一次性位置 prompt 引數（如 `-p`/`--print`/`--prompt`/`--prompt-interactive`/`-i` 與尾端自由文字 prompt）。
- 對話 ID 必須以 ASCII 英數字開頭，且僅允許 `[A-Za-z0-9_-]`；含空白、換行或非法字元者一律拒絕。
- **嚴格白名單過濾**：僅保留下列安全組態旗標（帶值旗標的值不得為空、不得以 `-` 開頭、不得含控制字元）；任何未列於白名單之旗標（刻意排除 `--settings`、`--mcp-config`、`--setting-sources` 等敏感或未驗證設定檔參數）一律拒絕解析並略過重啟：
  - `codex`：`-m`/`--model`、`-p`/`--profile`、`-s`/`--sandbox`、`-a`/`--ask-for-approval`、`--add-dir`、`--enable`、`--disable`、`--search`、`--no-alt-screen`、`--no-daemon`、`--approve-for-me`、`--dangerously-bypass-approvals-and-sandbox`、`--dangerously-bypass-hook-trust`（移除原 `-C`/`--cd` 以實際 `cwd` 為準）。
  - `claude`：`--model`、`--fallback-model`、`--permission-mode`、`--agent`、`--add-dir`、`--allowedTools`/`--allowed-tools`、`--disallowedTools`/`--disallowed-tools`、`--strict-mcp-config`、`--verbose`、`--dangerously-skip-permissions`、`--allow-dangerously-skip-permissions`、`--chrome`/`--no-chrome`。
  - `agy`：`--model`、`--mode`、`--effort`、`--agent`、`--project`、`--add-dir`、`--sandbox`、`--dangerously-skip-permissions`。
- 依工具已核對契約組裝明確續接命令：
  - `codex`：`<bin> resume [preserved_args...] <conversation_id>`
  - `claude`：`<bin> --resume <conversation_id> [preserved_args...]`
  - `agy`：`<bin> --conversation <conversation_id> [preserved_args...]`
- 所有參數與 `cwd` 皆經 `host::shell_escape_posix` 安全轉義，外層組裝為 `cd -- <escaped_cwd> && <escaped_cmd>`。

輸出與副作用：

- 回傳安全可執行的原位重啟命令字串。

失敗或禁止行為：

- 禁止重播一次性初始 prompt 導致工具重啟後重複執行使用者過去的指令。

#### TL-06：優雅退出按鍵序列與重啟錯誤偵測

適用條件：

- `engine` 執行優雅退出或驗證重啟後畫面。

輸入或觸發：

- `graceful_exit_sequence()`、`detect_fatal_resume_error(screen_text)`。

行為規則：

- 優雅退出序列採用工具標準互動結束指令（如 `/exit` + Enter，依各工具實機驗證結果可調整並記錄於查證文件），不直接送 `SIGKILL`。
- 驗證畫面若出現已知致命續接錯誤字樣（如 `session not found`、`conversation not found`、`unknown option`、`invalid uuid`、`error:` 並已退回 shell），回傳 `Some(error_code)` 觸發失敗復原。

輸出與副作用：

- 純函式，回傳按鍵序列或錯誤判定。

失敗或禁止行為：

- 禁止將一般工具輸出中的普通英文單字誤判為啟動失敗（須搭配退出或致命啟動錯誤特徵）。

#### TL-07：Claude 官方原位重啟命令（`/restart`，別名 `/update`）明示判定

適用條件：

- `Claude` 實例已處於安全閒置（`Idle`）且通過前置安全檢核，由 `engine` 決定優先採用 `/restart` 或回退既有 `/exit` + `--resume` 策略。

輸入或觸發：

- 當前可見終端機畫面文字（官方 footer 區域）與 `ToolKind`。

行為規則：

- **外部契約依據**：依 `https://code.claude.com/docs/en/commands`，僅 `Claude` 於版本 `>= 2.1.288`、Pro／Max／Ultra 方案且原生 macOS／Linux（非 WSL）環境提供 `/restart`（`/update` 為別名）。
- **嚴格官方 footer 明示規則**：
  - 僅當 `tool == ToolKind::Claude`、狀態已確認為 `Idle`，且**官方狀態列／footer 明確顯示 `/restart`（或別名 `/update`）可用**時，才回傳原位重啟命令（預設送出 `/restart`）。
  - `Codex` 與 `Agy` 未查到同等官方原位重啟命令，一律回傳不適用（維持既有 `/exit` + 明確 ID 續接策略）。
- **禁止猜測（Fail-Closed）**：
  - 禁止僅憑版本號（即使 `>= 2.1.288`）判定可用。
  - 禁止因對話本文、歷史輸出、工具執行結果或說明文字中出現 `/restart` 或 `/update` 字樣就判定可用。
  - 若官方 footer 未明示可用或畫面格式不明，一律回傳不可用（交由 `engine` 依 `ENG-05` 決定回退既有明確 ID 重啟或安全略過）。

輸出與副作用：

- 純唯讀判定，回傳是否可使用官方 `/restart` 命令；無任何外部寫入。

失敗或禁止行為：

- 禁止在未確認 `Idle` 或未見官方 footer 明示可用時回傳 `/restart`。
- 禁止將 `/restart` 規則套用於 `Codex` 或 `Agy`。

## 實作設計

### 實作位置與執行平台

| 項目 | 內容 |
|---|---|
| 程式位置 | `src/tool.rs`（更新執行器位於 `src/engine/update.rs`） |
| 執行平台與必要能力 | Rust（2021 edition）；macOS 與 Linux |

### 必要內部流程與設計約束

#### 保守狀態分類優先序

使用於公開入口：

- `ToolAdapter::classify_state`

落實規格：

- `TL-03`

必須固定的理由：

- 若先判斷閒置提示字元再判斷授權對話框或活躍子行程，可能將「畫面同時殘留舊提示列與權限詢問」的實例誤判為 `Idle` 而強制重啟。

```text
if screen_text.trim().is_empty():
    return Unknown
tail = last_15_non_empty_lines(screen_text)
if matches_approval_prompt(tail):
    return AwaitingApproval
if !process_info.active_child_pids.is_empty() or matches_busy_indicator(tail):
    return Busy
if matches_known_idle_prompt(tool, tail):
    return Idle
return Unknown
```
