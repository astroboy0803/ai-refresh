# 程式與 SDD 索引

查找正式程式對應的主要規格，依[程式與 SDD 索引規範](../standards/sdd/source-index.md)維護。

計算 SHA-256：在 repo 根目錄執行 `shasum -a 256 <程式路徑>`（Linux 使用 `sha256sum <程式路徑>`）。

| 程式檔案路徑 | SHA-256 | 主要 SDD 文件路徑 |
|---|---|---|
| [`src/bin/coverage-gate.rs`](../src/bin/coverage-gate.rs) | `d8ae6018593814c698ebcf56d8375897f773ba67857543077f7aa150254f34c8` | [specs/bin/coverage-gate/spec.md](bin/coverage-gate/spec.md) |
| [`src/bin/coverage-run.rs`](../src/bin/coverage-run.rs) | `a768f006c9c2093792f5eda956556affd64b84e472b2d7b0567981c91a5cd971` | [specs/bin/coverage-run/spec.md](bin/coverage-run/spec.md) |
| [`src/cli.rs`](../src/cli.rs) | `425221ea5b6fe51c424989512d09fc849d944680b7cb4e42d1f5f9e9ec853435` | [specs/cli/spec.md](cli/spec.md) |
| [`src/engine.rs`](../src/engine.rs) | `79737eb7448727041f07a357c1f88d89b41cd646d77c52a467195dc4497fb6c6` | [specs/engine/spec.md](engine/spec.md) |
| [`src/engine/update.rs`](../src/engine/update.rs) | `ff4c9ed0188068da898c455f45c172653d6a0341040ab723ec0795a1384b623e` | [specs/engine/spec.md](engine/spec.md) |
| [`src/host.rs`](../src/host.rs) | `3da9baa552f4539018b0a271bbea12d661664681e41f93bdc3853382fd941b62` | [specs/host/spec.md](host/spec.md) |
| [`src/host/process.rs`](../src/host/process.rs) | `384084936f9f905fd12b9c8ab571e6cb8b71c1affd5ddfe4740c41f71689c1d4` | [specs/host/spec.md](host/spec.md) |
| [`src/lib.rs`](../src/lib.rs) | `4991c7424304a0416e68b9d0b9a4014b30667a9c5f11a0a2e8ca8a3c2924860d` | [specs/cli/spec.md](cli/spec.md) |
| [`src/main.rs`](../src/main.rs) | `736e0e95e6f08f8ec02b0a675600df85c889e266b038399a67a485c4d19df3f7` | [specs/cli/spec.md](cli/spec.md) |
| [`src/model.rs`](../src/model.rs) | `3e3d60a1b6ebb788467ea4add4207f5fefebb6cc38105ea4299f2d1e86c5df00` | [specs/model/spec.md](model/spec.md) |
| [`src/tool.rs`](../src/tool.rs) | `f7ef1558080765ae05a2d298d08863245e1076ba058dea1451245a21bc3c147e` | [specs/tool/spec.md](tool/spec.md) |
| [`src/tools.rs`](../src/tools.rs) | `4a378e3d8396513555308f082acd94bb82250c3821f644c323a34c939db91f65` | [specs/tools/file_lock/spec.md](tools/file_lock/spec.md) |
