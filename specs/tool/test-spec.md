# Tool 工具適配器測試規格

## 驗收原則

- 遵循 [SDD 規範](../../standards/sdd/standard.md#開發與測試) 與 [專案測試要求](../../standards/project/testing.md)。
- 全數預設測試為 100% 離線單元測試，使用合成畫面與合成 `argv`，絕不呼叫真實 `codex`、`claude`、`agy` 或 `brew`。

## 測試範圍：版本偵測、保守狀態分類、明確對話 ID 與命令重建

### TL-T01：三種工具版本字串與 Homebrew Cask 來源解析

對應規格：[specs/tool/spec.md](spec.md) `TL-01`、`TL-02`

測試目標：

驗證 `codex`、`claude`、`agy` 的 `--version` 解析與 Caskroom 路徑辨識，且未知套件名稱時拒絕猜測。

#### Given

- 合成版本輸出：`codex-cli 0.178.0`、`2.1.348 (Claude Code)`、`1.5.32`，以及指向 `/opt/homebrew/Caskroom/claude-code@latest/2.1.348/claude` 與 `/opt/homebrew/bin/agy` 的路徑。

#### When

- 呼叫各工具 `probe_installed()`。

#### Then

- 版本分別解析為 `0.178.0`、`2.1.348`、`1.5.32`。
- `claude` 辨識為 `HomebrewCask("claude-code@latest")`、`agy` 辨識為 `Direct`。

### TL-T02：保守狀態分類優先序（待授權 > 忙碌 > 閒置 > 未知）

對應規格：[specs/tool/spec.md](spec.md) `TL-03`

測試目標：

確認當畫面同時包含提示符號與授權詢問、或存在活躍子行程時，絕不誤判為 `Idle`；空白或未知畫面一律判 `Unknown`。

#### Given

- 五組合成畫面與行程狀態：空白畫面、權限確認畫面、活躍子行程＋閒置畫面、純待機畫面、未知版面文字。

#### When

- 逐一呼叫 `classify_state()`。

#### Then

- 分別回傳 `Unknown`、`AwaitingApproval`、`Busy`、`Idle`、`Unknown`。

### TL-T03：明確對話 ID 萃取與拒絕 `--last`/`--continue`

對應規格：[specs/tool/spec.md](spec.md) `TL-04`

測試目標：

確認只接受明確 ID，對 `--last`、`--continue` 或無 ID 啟動一律回傳 `None`。

#### Given

- 六組 `argv`：`codex resume 0194-uuid`、`codex resume --last`、`claude --resume abc-123`、`claude --continue`、`agy --conversation conv-99`、`agy -c`。

#### When

- 呼叫 `extract_conversation_id()`。

#### Then

- 明確 ID 三組分別回傳 `Some("0194-uuid")`、`Some("abc-123")`、`Some("conv-99")`。
- 其餘三組皆回傳 `None`。

### TL-T04：安全續接命令重建（保留組態參數、過濾一次性 prompt）

對應規格：[specs/tool/spec.md](spec.md) `TL-05`

測試目標：

確認重建命令保留 `--model`、`--sandbox`、`--mode` 等安全參數，移除一次性 prompt 與舊 `--continue`/`--last`，並正確轉義 `cwd`。

#### Given

- 原 `argv` 含 `--model o3 --sandbox workspace-write "initial prompt"`、明確對話 ID `sess-1`、`cwd` `/workspace/my repo`。

#### When

- 呼叫 `build_resume_command()`。

#### Then

- 輸出包含 `cd -- '/workspace/my repo' &&`、`--model 'o3'`、`--sandbox 'workspace-write'` 與明確 ID `'sess-1'`，且不含 `'initial prompt'`。

### TL-T09：Claude 官方 footer 明示 `/restart`（別名 `/update`）判定且禁止猜測

對應規格：[specs/tool/spec.md](spec.md) `TL-07`

測試目標：

確認僅當 `Claude` 官方 footer 明示 `/restart`（或別名 `/update`）可用時才判定支援原位重啟；僅憑版本 `>= 2.1.288`、對話一般文字出現 `/restart`／`/update`，或針對 `Codex`／`Agy` 時，一律判為不可用。

#### Given

- 五組合成畫面與工具輸入：
  1. `Claude` 閒置畫面，官方 footer 明示 `/restart` 可用；
  2. `Claude` 閒置畫面，官方 footer 明示別名 `/update` 可用；
  3. `Claude` 閒置畫面（版本 `>= 2.1.288`），一般對話文字提到 `/restart` 或 `/update`，但官方 footer 未明示可用；
  4. `Claude` 非閒置畫面（含草稿或授權提示），即使 footer 含 `/restart`；
  5. `Codex` 與 `Agy` 閒置畫面（即使文字出現 `/restart`）。

#### When

- 逐一呼叫官方原位重啟判定邏輯。

#### Then

- 僅情境 1、2 判定為可使用官方 `/restart`。
- 情境 3、4、5 一律判定為不可用（絕不從版本號或一般文字猜測）。

## 測試實作

### 案例追溯

| 案例 ID | 測試檔案與名稱 | 測試類型 | 執行類別 | 前置資料與失敗控制 | 實際呼叫 | 結果與副作用檢查 | 測試後清理 |
|---|---|---|---|---|---|---|---|
| TL-T01 | `src/engine/test.rs`／`engine::test::update_commands` | 單元 | 預設 | 合成 Homebrew Cask 與獨立路徑 | `engine::update::plan(...)` | 斷言 `brew upgrade --cask`、拒絕未知 cask、`agy update` | 無 |
| TL-T02 | `src/tool/test.rs`／`tool::test::classify_state_fail_closed_priority` | 單元 | 預設 | 五組合成畫面與行程 | `classify_state(tool, screen, children)` | 斷言五組狀態完全符合優先序 | 無 |
| TL-T03 | `src/tool/test.rs`／`tool::test::extract_explicit_conversation_id_only` | 單元 | 預設 | 六組 `argv` 陣列 | `extract_conversation_id(tool, &argv)` | 斷言明確 ID 通過、`--last`/`--continue` 為 `None` | 無 |
| TL-T04 | `src/tool/test.rs`／`tool::test::build_resume_command_preserves_flags_drops_prompt` | 單元 | 預設 | 合成 `argv`、ID 與含空白 `cwd` | `build_resume_command(...)` | 斷言保留旗標、移除 prompt、正確轉義 | 無 |
| TL-T05 | `src/tool/test.rs`／`tool::test::sensitive_settings_are_rejected` | 單元 | 預設 | 含 `--settings` 之 `claude` `argv` | `build_resume_command(...)` | 斷言敏感設定旗標一律拒絕 | 無 |
| TL-T06 | `src/tool/test.rs`／`tool::test::ambiguous_and_unsafe_resume` | 單元 | 預設 | 含 `--last`/非法字元/未送出草稿/spinner 畫面 | `extract_conversation_id`、`classify_state` | 斷言全部拒絕或非 `Idle` | 無 |
| TL-T07 | `src/tool/test.rs`／`tool::test::inline_ids_are_validated_and_rebuilt_once` | 單元 | 預設 | 含 `--resume=<id>`、`--conversation=<id>` 及重複／非法等號 ID 之 `argv` | `extract_conversation_id`、`build_resume_command` | 斷言合法等號 ID 單次解析並重建為標準續接命令，重複或非法者拒絕 | 無 |
| TL-T08 | `src/tool/test.rs`／`tool::test::idle_requires_an_empty_prompt_and_a_known_footer`、`approval_mentions_alone_are_inconclusive`、`narrow_footer_warning_and_activity`、`clipped_auto_placeholder_does_not_accept_drafts` | 單元 | 預設 | 含三工具已知 footer＋空提示符、窄窗／截斷提示、設定與既有核准詞、帶草稿提示列與授權提示畫面 | `classify_state(tool, screen, false)` | 斷言僅已知 footer＋空提示符為 `Idle`，窄窗折行／截斷與帶草稿保守判 `Unknown`，授權對話框判 `AwaitingApproval` | 無 |
| TL-T09 | `src/tool/test.rs`／`tool::test::claude_restart_is_only_a_live_footer_offer` | 單元 | 預設 | 合成 `Claude` 官方 footer 含／不含 `/restart`／`/update`、一般文字干擾、非閒置與 `Codex`/`Agy` 畫面 | `TL-07` 判定介面 | 斷言僅 `Claude` 閒置且官方 footer 明示時可用；版本號與一般文字不觸發；`Codex`/`Agy` 一律不可用 | 無 |
