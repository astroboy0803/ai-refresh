# ai-refresh 執行任務清單

> 僅追蹤未完成待辦；P0–P3 與 **`v0.2.0` 發行版**（65 通過／0 失敗／2 忽略、13/13 正式檔逐檔 ≥ 90% Coverage Gate 最低 91.16%〔納入 `src/engine/scan.rs`〕、`rustfmt` 與 release build 通過、macOS 唯讀盤點效能實測〔原 shell 24.794s／12 列 → 1.030s／32 列；另次 JSON 6.024s、30 `tmux` 前景逐項吻合 + 2 直連、21/32 項身分未完整確認僅供盤點不可重啟〕、全套文件與 `specs/index.md` 13 檔 SHA-256 定稿）均已完成並移除，歷史由 Git 追溯。
> 實作與驗證一律遵守 [AGENTS.md](../../AGENTS.md) 與 [SDD 規範](../../standards/sdd/standard.md)。

## 當前階段：殘餘限制追蹤與 P4（`v0.2.0` 發行版文件已定稿；本次未執行真實重啟及更新、尚未執行 Linux 或遠端 CI）

### 殘餘限制與待評估項目（實機動作須使用者明示授權）
- [ ] 在本機路由恢復連線且獲使用者明示授權後，補測真實 `claude` CLI 對話續接與官方 `/restart` 實機行為（本次真實 `claude` TUI 信任後退出，`-p` 模式遇本機路由 `ECONNREFUSED` 未取得回覆）
- [ ] 排查隔離 `iTerm2` 顯式實測曾出現一次安全跳過後重跑通過的未重現原因（`tests/isolated.rs::isolated_iterm`）
- [ ] 在獲使用者另行明示授權下，評估是否補測真實套件升級（目前全程無真實升級）

### P4：Linux 實機與遠端 CI 驗收（須使用者明示授權）
- [ ] 於 Linux 環境實機驗證 `/proc/<pid>/cmdline`、`/proc/<pid>/cwd`、`/proc/<pid>/exe`、`/proc/<pid>/stat` 解析與 `tmux` 端到端流程
- [ ] 於遠端 GitHub Actions 驗證 `.github/workflows/ci.yml` 的 `ubuntu-latest`／`macos-latest` 矩陣測試、覆蓋率門檻與 `refs/tags/v*` 打包流程
- [ ] 驗證完成後才將 Linux 與遠端 CI 狀態更新為已實機驗收
