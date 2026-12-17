# FileLock 單實例鎖測試規格

## 驗收原則

- 遵循 [SDD 規範](../../../standards/sdd/standard.md#開發與測試) 與 [專案測試要求](../../../standards/project/testing.md)。
- 僅操作暫存目錄，100% 離線。

## 測試範圍：取鎖、衝突與釋放

### FL-T01：獨佔取鎖、衝突回傳 Busy 與 Drop 後重新取鎖

對應規格：[specs/tools/file_lock/spec.md](spec.md) `FL-01`、`FL-02`

#### Given

- 暫存目錄中的鎖檔路徑。

#### When

- 連續兩次呼叫 `FileLock::try_acquire`，再釋放第一個鎖後第三次呼叫。

#### Then

- 第一次成功、第二次回傳 `LockError::Busy`、釋放後第三次成功。

## 測試實作

### 案例追溯

| 案例 ID | 測試檔案與名稱 | 測試類型 | 執行類別 | 前置資料與失敗控制 | 實際呼叫 | 結果與副作用檢查 | 測試後清理 |
|---|---|---|---|---|---|---|---|
| FL-T01 | `src/engine/test.rs`／`engine::test::lock_before_discovery` | 單元 | 預設 | `TempDir` 預先持有 `FileLock` 與 `AI_REFRESH_LOCK` | `FileLock::try_acquire(&path)`、`RefreshEngine::with_dependencies` | 斷言鎖衝突立即回傳 `LockBusy`（結束碼 `15`）且未觸發宿主探索 | 自動釋放鎖並刪除 `TempDir` |
