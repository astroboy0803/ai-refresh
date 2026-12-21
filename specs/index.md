# 程式與 SDD 索引

查找正式程式對應的主要規格，依[程式與 SDD 索引規範](../standards/sdd/source-index.md)維護。

計算 SHA-256：在 repo 根目錄執行 `shasum -a 256 <程式路徑>`（Linux 使用 `sha256sum <程式路徑>`）。

| 程式檔案路徑 | SHA-256 | 主要 SDD 文件路徑 |
|---|---|---|
| [`src/bin/coverage-gate.rs`](../src/bin/coverage-gate.rs) | `d8ae6018593814c698ebcf56d8375897f773ba67857543077f7aa150254f34c8` | [specs/bin/coverage-gate/spec.md](bin/coverage-gate/spec.md) |
| [`src/bin/coverage-run.rs`](../src/bin/coverage-run.rs) | `a768f006c9c2093792f5eda956556affd64b84e472b2d7b0567981c91a5cd971` | [specs/bin/coverage-run/spec.md](bin/coverage-run/spec.md) |
| [`src/cli.rs`](../src/cli.rs) | `651b1c26bf09249f65fc5c9af9a1283fde68f55775efaa868313d5c45d200964` | [specs/cli/spec.md](cli/spec.md) |
| [`src/engine.rs`](../src/engine.rs) | `a644353a63cfc5ba0d2e4b33503b15f1152cfd3dc21021b5ce8d20b37b31d14c` | [specs/engine/spec.md](engine/spec.md) |
| [`src/engine/scan.rs`](../src/engine/scan.rs) | `58ba8e53647b800b248cdbb675651bb1447d33060eb12ef8ebb47937dfe7ff63` | [specs/engine/spec.md](engine/spec.md) |
| [`src/engine/update.rs`](../src/engine/update.rs) | `1f4cfb905525f6d116d8a3f3d342b1fae9a3fbfdca9790e6804f5d1a39d07080` | [specs/engine/spec.md](engine/spec.md) |
| [`src/host.rs`](../src/host.rs) | `0586e9da42a62a40780ad3047289c29f2ef49347e8da45d81c013867d7af7834` | [specs/host/spec.md](host/spec.md) |
| [`src/host/process.rs`](../src/host/process.rs) | `a5ffbccd12574f619dc7fb25ca8ab020dc06bdaceaeeb834444930093de59955` | [specs/host/spec.md](host/spec.md) |
| [`src/lib.rs`](../src/lib.rs) | `4991c7424304a0416e68b9d0b9a4014b30667a9c5f11a0a2e8ca8a3c2924860d` | [specs/cli/spec.md](cli/spec.md) |
| [`src/main.rs`](../src/main.rs) | `736e0e95e6f08f8ec02b0a675600df85c889e266b038399a67a485c4d19df3f7` | [specs/cli/spec.md](cli/spec.md) |
| [`src/model.rs`](../src/model.rs) | `ae2309f0d8cd8b7cce89b5585ac2d20ad78b85c672320004d039fcf6639a3bc4` | [specs/model/spec.md](model/spec.md) |
| [`src/tool.rs`](../src/tool.rs) | `f7ef1558080765ae05a2d298d08863245e1076ba058dea1451245a21bc3c147e` | [specs/tool/spec.md](tool/spec.md) |
| [`src/tools.rs`](../src/tools.rs) | `2dc65442b268e76e5b4c2db1f2ec611dd793e08b0ee543fdf83fbf6351aa6c3b` | [specs/tools/file_lock/spec.md](tools/file_lock/spec.md) |
