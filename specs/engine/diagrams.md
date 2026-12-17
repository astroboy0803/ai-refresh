# Engine 圖表

## 安全原位重啟與失敗復原流程

類型：流程圖

依據：

- `ENG-01`、`ENG-03`、`ENG-04`、`ENG-05`、`ENG-06`、`ENG-07`

本圖要回答的問題：

單一終端機實例在更新後如何經過呼叫者排除、版本比對、保守狀態判定、二次複核、原位重啟、驗證與失敗復原。

```mermaid
flowchart TD
    Start[取得去重後目標實例] --> Caller{是否為呼叫者}
    Caller -->|是| SkipCaller[略過 SkipCaller]
    Caller -->|否| Ver{版本是否已變更}
    Ver -->|否| SkipVer[略過 SkipUpToDate]
    Ver -->|是| Meta{是否有明確對話 ID 與 cwd}
    Meta -->|否| SkipId[略過 SkipMissingConversationId]
    Meta -->|是| State{保守狀態分類}
    State -->|AwaitingApproval 或 Unknown| SkipSafe[立即略過不動]
    State -->|Busy| WaitFlag{是否啟用 wait 模式}
    WaitFlag -->|否| SkipBusy[立即略過不動]
    WaitFlag -->|是| Poll[有界輪詢等待轉為 Idle]
    Poll -->|逾時或轉為非忙碌未知| SkipTimeout[略過不動]
    Poll -->|轉為 Idle| Recheck
    State -->|Idle| Recheck{送鍵前即時二次複核}
    Recheck -->|PID 變動或已非 Idle| SkipRace[中止並略過]
    Recheck -->|仍為 Idle| Exit[送出優雅退出並等待原 PID 結束]
    Exit -->|退出逾時| FailExit[回報 FailedExitTimeout 禁止 SIGKILL]
    Exit -->|已退出| Launch[原位送出 cd 與明確對話 ID 續接命令]
    Launch --> Verify{四項重啟後驗證}
    Verify -->|全部通過| Done[標記 RestartedVerified]
    Verify -->|驗證失敗| Recover{已退回 shell 且舊檔仍在}
    Recover -->|是| TryOnce[單次復原舊版並驗證]
    Recover -->|否| FailReport[保留 pane 並輸出手動復原指令]
    TryOnce -->|成功| Recovered[標記 RecoveredToPreviousVersion]
    TryOnce -->|失敗| FailReport
```
