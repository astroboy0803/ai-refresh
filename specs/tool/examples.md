# Tool 使用範例

## 使用原則

- 範例使用示意對話 ID（`11111111-2222-3333-4444-555555555555`）與示意路徑（`/workspace/demo`），不執行真實工具更新。

## 重建明確續接命令

### 為三種工具產生原位續接命令

說明：

展示 `codex`、`claude`、`agy` 在保留原參數下重建的明確續接命令形式。

規格依據：

- `TL-04`、`TL-05`

前置條件：

- 已解析出明確對話 ID 與有效 `cwd`。

操作方式：

```text
codex:  cd -- '/workspace/demo' && '/opt/homebrew/bin/codex' 'resume' '--sandbox' 'workspace-write' '11111111-2222-3333-4444-555555555555'
claude: cd -- '/workspace/demo' && '/opt/homebrew/bin/claude' '--resume' '11111111-2222-3333-4444-555555555555' '--permission-mode' 'plan'
agy:    cd -- '/workspace/demo' && '/opt/homebrew/bin/agy' '--conversation' '11111111-2222-3333-4444-555555555555' '--mode' 'plan'
```

預期結果：

- 三種工具皆使用明確對話 ID 續接，不依賴 `--last` 或 `--continue`，且原工作目錄與組態參數完整保留。
