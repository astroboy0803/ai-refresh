# Engine 核心協作測試規格

## 驗收原則

- 遵循 [SDD 規範](../../standards/sdd/standard.md#開發與測試) 與 [專案測試要求](../../standards/project/testing.md)。
- 全部預設測試 100% 離線，注入假 `TerminalHost`、假 `ProcessInspector`、假 `ToolAdapter` 與虛擬 `Clock`，絕不呼叫真實終端機或等待真實牆上時間。

## 測試範圍：安全閘門、批次更新、`--wait`、原位重啟、驗證與復原

### ENG-T01：`--status` 與 `--dry-run` 嚴格零副作用

對應規格：[specs/engine/spec.md](spec.md) `ENG-01`、`ENG-02`

測試目標：

確認 `status` 與 `dry_run` 皆不觸發工具更新、不送出任何按鍵或指令、且正確排除呼叫者與重複的內嵌 `tmux` session。

#### Given

- 假宿主回傳 1 個呼叫者 `tmux` pane、1 個閒置且版本落後之 `tmux` pane、1 個內嵌 `tmux` 的 `iTerm2` session。

#### When

- 分別以 `RunMode::Status` 與 `RunMode::DryRun` 呼叫 `RefreshEngine::execute`。

#### Then

- 假 `ToolAdapter::update` 呼叫次數為 `0`，假 `TerminalHost::send_*` 呼叫次數為 `0`。
- 呼叫者標記 `SkipCaller`，內嵌 `tmux` 之 `iTerm2` session 被去重排除。
- `dry_run` 對閒置落後實例標記 `WouldRestart`。

### ENG-T02：版本未變更與非 Idle（Busy／AwaitingApproval／Unknown）絕不重啟

對應規格：[specs/engine/spec.md](spec.md) `ENG-03`、`ENG-04`

測試目標：

確認僅有「確定 `Idle` 且版本已變更且具明確對話 ID」的實例被重啟，其餘全部安全略過。

#### Given

- 五個非呼叫者實例：`Idle`＋已最新、`Idle`＋新版＋缺對話 ID、`Busy`＋新版、`AwaitingApproval`＋新版、`Unknown`＋新版。

#### When

- 以 `RunMode::Refresh` 呼叫 `RefreshEngine::execute`。

#### Then

- 五個實例全數零送鍵，分別標記 `SkipUpToDate`、`SkipMissingConversationId`、`SkipNotIdle(Busy)`、`SkipNotIdle(AwaitingApproval)`、`SkipNotIdle(Unknown)`。

### ENG-T03：`--wait` 僅等待 Busy 轉為 Idle，不等待 AwaitingApproval／Unknown 且受逾時約束

對應規格：[specs/engine/spec.md](spec.md) `ENG-04`

測試目標：

確認 `--wait` 輪詢等待 `Busy` 實例至轉為 `Idle` 後完成重啟；另一個持續 `Busy` 實例在虛擬時鐘逾時後安全略過；`AwaitingApproval` 立刻略過不輪詢。

#### Given

- 實例 A（`Busy` → 第 2 次輪詢轉為 `Idle`）、實例 B（持續 `Busy` 超過 `wait_timeout`）、實例 C（`AwaitingApproval`）。

#### When

- 以 `RunMode::RefreshWait` 與虛擬 `Clock` 執行。

#### Then

- 實例 A 完成原位重啟與驗證；實例 B 標記 `SkipWaitTimeout`；實例 C 立刻標記 `SkipNotIdle(AwaitingApproval)` 且未進入等待迴圈。

### ENG-T04：送出前二次複核攔截競態（TOCTOU）

對應規格：[specs/engine/spec.md](spec.md) `ENG-05`

測試目標：

確認初次盤點為 `Idle`，但在送出退出按鍵前的二次複核已轉為 `Busy` 時，立即中止並不送出任何按鍵。

#### Given

- 假宿主第 1 次讀取為 `Idle`，第 2 次（二次複核）轉為 `Busy`。

#### When

- 以 `RunMode::Refresh` 執行。

#### Then

- `send_keys` 與 `send_command` 呼叫次數皆為 `0`，實例標記 `SkipNotIdle(Busy)`。

### ENG-T05：原位重啟成功並通過四項重啟後驗證

對應規格：[specs/engine/spec.md](spec.md) `ENG-05`、`ENG-06`

測試目標：

確認優雅退出 → 原位重啟（保留 `cwd`、明確對話 ID、參數）→ 新 PID／新版本／存活觀察窗／無致命錯誤四項驗證全部通過。

#### Given

- 閒置實例（舊 PID `1001`、舊版 `0.177.0`、明確 ID `sess-a`、`cwd` `/workspace/app`），更新後目標版本 `0.178.0`，假宿主在送出退出後結束 `1001` 並在收到重啟指令後啟動新 PID `2002`（`0.178.0`）。

#### When

- 以 `RunMode::Refresh` 執行。

#### Then

- 依序收到優雅退出與 `cd -- '/workspace/app' && ... sess-a` 指令；結果標記 `RestartedVerified`，記錄新 PID `2002`。

### ENG-T06：驗證失敗觸發單次安全復原與手動復原指引

對應規格：[specs/engine/spec.md](spec.md) `ENG-07`

測試目標：

確認新版啟動崩潰退回 shell 時，若舊版 binary 仍存在則嘗試最多一次復原；若舊版 binary 已不存在則不強殺且輸出明確手動復原指令。

#### Given

- 案例 A：新版啟動失敗退回 shell，舊版 binary 存在，單次復原成功。
- 案例 B：新版啟動失敗退回 shell，舊版 binary 已不存在。

#### When

- 以 `RunMode::Refresh` 執行。

#### Then

- 案例 A 標記 `RecoveredToPreviousVersion`，復原僅嘗試 1 次，附 `manual_recovery_command`。
- 案例 B 標記 `FailedVerification`，零關閉 pane，附 `manual_recovery_command`。

### ENG-T07：Claude 官方 footer 明示 `/restart` 優先重啟、未支援回退與不明略過

對應規格：[specs/engine/spec.md](spec.md) `ENG-05`、`ENG-06`、[specs/tool/spec.md](../tool/spec.md) `TL-07`

測試目標：

驗證 `Claude` 更新後於安全閒置狀態：(A) 官方 footer 明示 `/restart`（或 `/update`）可用時優先送出 `/restart`（零 `/exit`）並驗證同一對話與新版本；(B) 未明示支援且具明確對話 ID 時回退既有 `/exit` + `claude --resume <id>`；(C) 狀態不明或無明確對話 ID 且無官方 footer 明示時保守略過零送鍵；(D) `Codex` 與 `Agy` 一律維持既有策略。

#### Given

- 四組非呼叫者待更新實例：
  - 案例 A：`Claude` 閒置且官方 footer 明示 `/restart` 可用（更新後新行程切換至新版且維持同一對話）。
  - 案例 B：`Claude` 閒置且官方 footer 未明示 `/restart`（版本雖 `>= 2.1.288`），但具明確 `--resume <id>` 與合法互動父 shell。
  - 案例 C：`Claude` 閒置且官方 footer 未明示 `/restart`，且無明確對話 ID（或狀態為 `Unknown`）。
  - 案例 D：`Codex`／`Agy` 閒置且具明確 ID（畫面文字含 `/restart` 字樣）。

#### When

- 以 `RunMode::Refresh` 執行 `RefreshEngine::with_dependencies`。

#### Then

- 案例 A 僅送出 `/restart`（不送 `/exit`），通過版本與同一對話驗證後標記 `RestartedVerified`。
- 案例 B 回退既有策略：依序送出 `/exit` 與 `cd -- <cwd> && <claude> --resume <id>`，驗證通過標記 `RestartedVerified`。
- 案例 C 零送鍵，標記對應略過原因（`MissingConversationId` 或 `NotIdle(Unknown)`）。
- 案例 D 維持既有 `/exit` + 明確 ID 續接策略，絕不送出 `/restart`。

### ENG-T08：Claude `/restart` 驗證失敗不二次退出

對應規格：[specs/engine/spec.md](spec.md) `ENG-06`、`ENG-07`

測試目標：

確認 `Claude` 送出官方 `/restart` 後，若新版本未生效、對話 ID 不符、出現致命錯誤或驗證逾時，引擎絕不再次送出 `/exit`、不發送 `SIGKILL`、不關閉 pane，並回報 `FailedVerification`（結束碼 `12`）與手動復原指令。

#### Given

- `Claude` 閒置且官方 footer 明示 `/restart` 可用；送出 `/restart` 後假宿主未切換至目標版本（或對話 ID 不符／逾時）。

#### When

- 以 `RunMode::Refresh` 執行 `RefreshEngine::with_dependencies`。

#### Then

- 終端機僅收到 1 次 `/restart`，`/exit` 送鍵次數為 `0`，零 `SIGKILL`，零關閉 pane。
- 實例標記 `FailedVerification`，提供脫敏診斷與 `manual_recovery_command`（CLI 結束碼 `12`）。

### ENG-T09：`--status --timeout` 總盤點逾時保留部分結果並跳過未確認實例

對應規格：[specs/engine/spec.md](spec.md) `ENG-01`、`ENG-02`

測試目標：

驗證 `--status` 在總盤點耗時超過 `--timeout`（預設 30 秒）時，立即停止等待剩餘節點，保留已完成盤點的部分結果與逾時 `warnings`，所有未確認實例安全跳過且零寫入副作用。

#### Given

- 假宿主含 3 個終端機節點：前 2 個迅速完成盤點，第 3 個模擬阻塞超過總逾時上限（透過虛擬時鐘或可控延遲模擬）。

#### When

- 以 `RunMode::Status` 與 `status_timeout = Some(30)` 呼叫 `RefreshEngine::with_dependencies`。

#### Then

- 回傳已完成的前 2 筆部分結果，未確認的第 3 筆安全跳過（不得推測為 `Idle`）。
- `report.warnings` 包含總盤點逾時摘要；零取鎖、零更新、零送鍵。

### ENG-T10：`--reload` 與 `--dry-run --reload` 主動同版重啟續接（零升級、保留全部安全閘門、禁跨帳號送出提示）

對應規格：[specs/engine/spec.md](spec.md) `ENG-08`、`ENG-05`、`ENG-06`

測試目標：

驗證 `--reload` 即使執行中版本與磁碟安裝版本相同，仍可安全原位重啟續接且全程不執行工具升級；`--dry-run --reload` 零副作用預演；所有既有安全硬規則（呼叫者排除、脫離終端機保護、明確 ID、草稿、忙碌、待授權、二次複核）全數生效，且絕不自動送出測試 prompt。

#### Given

- 合成多實例環境（皆與磁碟已安裝版本相同）：(A) 確認 `Idle` 且具明確 ID 的非呼叫者實例；(B) 呼叫者自身；(C) 含草稿（`Unknown`）；(D) 忙碌（`Busy`）；(E) 待授權（`AwaitingApproval`）；(F) 無明確 ID。

#### When

- 分別以 `--dry-run --reload` 與正式 `--reload` 執行 `RefreshEngine::with_dependencies`。

#### Then

- 兩者皆呼叫 `updater.update` **0 次**（零升級）。
- `--dry-run --reload`：實例 A 標記 `WouldRestart`，其餘依序標記對應安全略過原因；零取鎖、零送鍵。
- 正式 `--reload`：送鍵前執行即時重新查證；僅實例 A 經優雅退出（或符合條件之 `Claude` 官方 `/restart`）原位續接並達 `RestartedVerified`，其餘零送鍵；全程未送出任何跨帳號驗證或測試 prompt。

## 測試實作

### 案例追溯

| 案例 ID | 測試檔案與名稱 | 測試類型 | 執行類別 | 前置資料與失敗控制 | 實際呼叫 | 結果與副作用檢查 | 測試後清理 |
|---|---|---|---|---|---|---|---|
| ENG-T01 | `src/engine/test.rs`／`engine::test::offline_cli_transactions`、`detached_caller_requires_valid_protection` | 單元 | 預設 | `AI_REFRESH_LOCK` 隔離鎖與 `Mock` 宿主（`--status`/`--dry-run`、脫離終端機無呼叫者與 `--protect-pane`） | `cli::run_with_args` → `RefreshEngine::with_dependencies` | 斷言更新與送鍵次數為 0、`--dry-run` 輸出 `caller unresolved` warning、未指定或不存在 `--protect-pane` 於正式更新回傳結束碼 `1`、合法 `--protect-pane` 標記 `Skipped(Caller)` | 自動清理 `TempDir` 與還原環境變數 |
| ENG-T02 | `src/engine/test.rs`／`engine::test::unsafe_states_never_update_or_send_terminal_input`、`restart_is_refused_without_proven_shell_ownership` | 單元 | 預設 | 授權／忙碌／空白畫面與無父 shell 擁有權情境 | `RefreshEngine::with_dependencies` | 斷言零更新與零送鍵、拒絕無父 shell 擁有權 | 自動清理 `TempDir` |
| ENG-T03 | `src/engine/test.rs`／`engine::test::wait_until_idle`、`transaction_refusal_matrix`（`wait-timeout`） | 單元 | 預設 | `FakeClock` 與狀態變化序列 | `RefreshEngine::with_dependencies`（`RefreshWait`） | 斷言等待轉 `Idle` 重啟與逾時 `WaitTimeout` | 自動清理 `TempDir` |
| ENG-T04 | `src/engine/test.rs`／`engine::test::transaction_refusal_matrix`（`busy`/`child`/`caller`/`rebound`）、`footer_rechecked_before_exit` | 單元 | 預設 | 更新後二次複核變更為忙碌／子行程／呼叫者／解綁／草稿輸入／授權提示 | `RefreshEngine::with_dependencies` | 斷言中止重啟、零送鍵並標記對應略過原因（`Unknown`/`AwaitingApproval`/`Busy` 等） | 自動清理 `TempDir` |
| ENG-T05 | `src/engine/test.rs`／`engine::test::in_place_restart_and_four_point_verification`、`two_panes_share_one_update`、`cask_catchup`、`isolated_update_executor` | 單元 | 預設 | 單 pane、雙 pane 共享更新、同源 Caskroom 舊版追齊與隔離 `SystemUpdateExecutor` | `RefreshEngine::with_dependencies`、`SystemUpdateExecutor` | 斷言指令含 `cwd` 與明確 ID、同源舊版免重更新直接續接、標記 `RestartedVerified` | 自動清理 `TempDir` |
| ENG-T06 | `src/engine/test.rs`／`engine::test::transaction_refusal_matrix`（`timeout`/`wrong-shell`/`version`/`id`/`fatal`/`missing`/`rollback-fail`/`recover`） | 單元 | 預設 | 退出逾時、錯誤 shell、版本／ID 不符、致命錯誤、舊檔遺失與單次復原 | `RefreshEngine::with_dependencies` | 斷言最多 1 次復原、零關閉 pane、含手動復原指令 | 自動清理 `TempDir` |
| ENG-T07 | `src/engine/test.rs`／`engine::test::claude_native_is_single_shot`、`pid_resolution_rechecked_and_never_overrides_conflicts`、`native_install_requires_same_directory_and_version` | 單元 | 預設 | `Claude` 官方 footer 明示 `/restart`（含無 `argv` ID 依 PID 證據）、未明示回退、不明略過、原生目錄／版本一致性與 `Codex`/`Agy` 對照 | `RefreshEngine::with_dependencies` | 斷言優先 `/restart`（零 `/exit`）、未支援回退 `/exit` + `--resume`、不明零送鍵、`Codex`/`Agy` 不送 `/restart` | 自動清理 `TempDir` |
| ENG-T08 | `src/engine/test.rs`／`engine::test::claude_native_is_single_shot`（`claude-timeout`、`claude-send-error`、`claude-wrong-id`、`claude-wrong-version`） | 單元 | 預設 | `Claude` 送出 `/restart` 後逾時、送出失敗、對話 ID 不符或版本不符 | `RefreshEngine::with_dependencies` | 斷言僅送出 1 次 `/restart`、不二次送出 `/exit`、不關閉 pane、標記 `FailedVerification`（結束碼 `12`） | 自動清理 `TempDir` |
| ENG-T09 | `src/engine/test.rs`／`engine::test::timed_status_retains_completed_rows_and_bounds_concurrency`、`bounded_read_command` | 單元 | 預設 | 假宿主模擬受控並行（上限 6 worker）與部分節點逾時阻塞 | `RefreshEngine::with_dependencies`（`Status`） | 斷言保留已完成部分結果、未確認節點安全跳過、`warnings` 記錄逾時、零寫入副作用 | 自動清理 `TempDir` |
| ENG-T10 | `src/engine/test.rs`／`engine::test::reload_never_upgrades`、`hint_only_is_never_a_write_target_or_caller_authority` | 單元 | 預設 | 同版多實例混合場景（閒置／呼叫者／草稿／忙碌／授權／無 ID／未確認候選） | `RefreshEngine::with_dependencies`（`DryRun`/`Refresh` + `reload: true`） | 斷言 `update` 呼叫 0 次、`--dry-run --reload` 零送鍵、正式 `--reload` 重新查證且僅重啟安全閒置實例、未確認候選不可重啟亦不具呼叫者授權效力、零自動測試 prompt | 自動清理 `TempDir` |
