# coverage-gate 使用範例

## 使用原則

- 需先執行 `coverage-run` 產生 JSON 報告。

## 執行逐檔 90% 覆蓋率門檻檢查

規格依據：`COV-GATE-01`

```bash
cargo run --locked --bin coverage-gate
```

預期結果：

- 印出 `src/` 逐檔 Line coverage 結果；全部 ≥ 90% 回傳結束碼 `0`，任一檔案不足或未載入回傳 `1`。
