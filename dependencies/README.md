# 第三方依賴與外部工具查證資料

本目錄保存 `ai-refresh` 實際引入的第三方 Rust crate（對應受版控 `Cargo.toml` 與 `Cargo.lock`）與外部終端機／目標 CLI 工具查證文件，維護規範見[第三方依賴維護](../standards/project/dependencies.md)，文件格式見[查證文件模板](templates/reference.md)。

> **誠實查證原則**：未經實機動態驗證之平台、套件升級路徑或畫面版面，一律於對應文件標註「未實機驗收」，不得宣稱已通過實機支援。

| 第三方名稱 | 類別 | 精確鎖定版本 / 狀態 | 查證文件 |
|---|---|---|---|
| `clap` | Rust 直接依賴 | `4.6.10`（`Cargo.lock` 已鎖定） | [clap.md](clap.md) |
| `serde` / `serde_json` | Rust 直接依賴 | `serde 1.0.230` / `serde_json 1.0.157`（`Cargo.lock` 已鎖定） | [serde.md](serde.md) |
| `libc` | Rust 直接依賴 | `0.2.191`（`Cargo.lock` 已鎖定） | [libc.md](libc.md) |
| `toml` | Rust 直接依賴 | `0.8.23`（`Cargo.lock` 已鎖定） | [toml.md](toml.md) |
| `tempfile` | Rust 開發依賴（`dev-dependencies`） | `3.27.0`（`Cargo.lock` 已鎖定） | [tempfile.md](tempfile.md) |
| Codex CLI（`codex`） | 目標 CLI 工具 | 已唯讀核對 `--help`/`resume`/`update`；**未實機驗收** | [codex-cli.md](codex-cli.md) |
| Claude Code（`claude`） | 目標 CLI 工具 | 已唯讀核對 `--help`/`update`；**未實機驗收** | [claude-code.md](claude-code.md) |
| Antigravity CLI（`agy`） | 目標 CLI 工具 | 已唯讀核對 `--help`/`help update`；**未實機驗收** | [antigravity-cli.md](antigravity-cli.md) |
| `tmux` | 外部終端機宿主 | 已唯讀核對命令契約；**macOS／Linux 均未實機驗收** | [tmux.md](tmux.md) |
| `iTerm2`（AppleScript） | 外部終端機宿主（僅 macOS） | 已唯讀核對 AppleScript 字典；**未實機驗收** | [iterm2.md](iterm2.md) |
