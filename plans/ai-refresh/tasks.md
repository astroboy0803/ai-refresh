# ai-refresh 執行任務清單

> 僅追蹤未完成待辦；P0–P3（治理文件、核心離線實作含 Claude 內建 `/restart` 優先與代理對話 ID 呼叫者比對、54 通過／0 失敗／2 ignored、隔離 `tmux` 與 `iTerm2` 顯式實測通過、12/12 正式檔逐檔 ≥ 90% Coverage Gate 最低 91.74%、`rustfmt` 與 release build 通過、最終 Release 唯讀盤點 21 實例、`codex`/`agy` 兩輪真實隨機碼明確 ID 續接驗收與測試終端清理、全套文件同步與 `specs/index.md` SHA-256 定稿）均已完成並移除，歷史由 Git 追溯。
> 實作與驗證一律遵守 [AGENTS.md](../../AGENTS.md) 與 [SDD 規範](../../standards/sdd/standard.md)。

## 當前階段：殘餘限制追蹤與 P4（P0–P3 已定稿；`claude` 真實重啟受本機路由限制未驗、無真實升級、尚未執行 Linux 或遠端 CI）

### 殘餘限制與待評估項目（實機動作須使用者明示授權）
- [ ] 在本機路由恢復連線且獲使用者明示授權後，補測真實 `claude` CLI 對話續接與官方 `/restart` 實機行為（本次真實 `claude` TUI 信任後退出，`-p` 模式遇本機路由 `ECONNREFUSED` 未取得回覆）
- [ ] 排查隔離 `iTerm2` 顯式實測曾出現一次安全跳過後重跑通過的未重現原因（`tests/isolated.rs::isolated_iterm`）
- [ ] 在獲使用者另行明示授權下，評估是否補測真實套件升級（目前全程無真實升級）

### P4：Linux 實機與遠端 CI 驗收（須使用者明示授權）
- [ ] 於 Linux 環境實機驗證 `/proc/<pid>/cmdline`、`/proc/<pid>/cwd`、`/proc/<pid>/exe`、`/proc/<pid>/stat` 解析與 `tmux` 端到端流程
- [ ] 於遠端 GitHub Actions 驗證 `.github/workflows/ci.yml` 的 `ubuntu-latest`／`macos-latest` 矩陣測試、覆蓋率門檻與 `refs/tags/v*` 打包流程
- [ ] 驗證完成後才將 Linux 與遠端 CI 狀態更新為已實機驗收
