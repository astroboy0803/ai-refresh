# 第三方依賴維護

- `dependencies/` 記錄本專案實際引用或整合的第三方 Rust crate 與外部程式（`tmux`、`iTerm2`、`codex`、`claude`、`agy` 及 `Cargo.toml` 直接依賴的 Rust crate），供後續查找來源、用途、安全審計與已核對契約。Rust 語言本體與標準函式庫不另建查證文件。
- 嚴格遵守**最小信任鏈原則**：僅引入必要基礎 crate（執行期直接依賴 `clap`、`serde`、`serde_json`、`libc`、`toml`；測試開發依賴 `tempfile`），不引入非官方 CLI 封裝庫或第三方自動化框架。每次新增或升級直接依賴前，須先建立或更新 `dependencies/<套件名>.md`（格式依[查證文件模板](../../dependencies/templates/reference.md)），並說明為何不可由標準庫替代。
- 變更依賴版本時，須同步核對 `Cargo.lock` 並驗證受影響功能的相容性與安全性；外部工具已發布新版本不代表本專案自動跟進或已驗證相容。
- 開發時的第三方查證與相容試驗使用 repo 外的隔離位置，絕不寫入或干擾使用者真實對話、正式設定或私人目錄。
