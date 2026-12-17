# coverage-run 使用範例

## 使用原則

- 僅收集預設離線測試覆蓋率，不執行 `#[ignore]` 顯式測試。

## 執行覆蓋率收集

規格依據：`COV-RUN-01`

```bash
cargo run --locked --bin coverage-run
```

預期結果：

- 依 `config/coverage.toml` 執行 `cargo test --locked` 並產出 `llvm-cov` JSON 報告，結束碼 `0`。
