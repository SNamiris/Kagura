# Kagura 代码库重构计划

2026-12-22 · 待实施 · [开发计划与里程碑](PLAN.md#6-里程碑) · [当前仓库结构](../core-design.md#2-仓库结构)

保留 `kagura-core`、`src-tauri` 和 `ui` 的边界。优先隔离真实库测试、归拢归档工具，再整理桌面测试和核心库依赖。前端结合 [M4.4 歌曲视图](PLAN.md#m4-进度)逐步调整。仓库目录调整不涉及[资产库目录](PLAN.md#2-目录结构资产库规范已按此迁移完成)或真实资产搬迁。

## 预期目录

下图列出主要路径，省略部分同级文件。`SongSection.tsx` 随 M4.4 落地。前端交互测试就绪后再提取 `useEditGuard.ts`。MCP 和 3D 预览暂不创建空目录。

```text
Kagura/
├── .cargo/config.toml
├── .local/                            本地开发数据，Git 忽略
├── crates/kagura-core/
│   ├── Cargo.toml
│   ├── src/
│   │   ├── lib.rs
│   │   ├── check.rs、consts.rs、layout.rs、naming.rs、scan.rs、schema.rs
│   │   ├── manifest.rs                 记录解析、编码、类型与资产引用遍历
│   │   ├── index/                      查询、存储、路径校验与重连
│   │   │   ├── paths.rs、detail.rs、query.rs、store.rs、relocate.rs
│   │   │   ├── dedup/、formats/
│   │   │   └── hash.rs、hash/parallel.rs
│   │   ├── parse/                      PMX、PMD、VMD
│   │   └── txn/                        编辑、日志与撤回
│   ├── examples/
│   │   ├── common/mod.rs               开发示例共用的索引路径
│   │   ├── apply_dup_merge/
│   │   │   ├── main.rs、journal.rs、tests.rs、plan.rs
│   │   │   └── plan/
│   │   │       ├── closeout.rs、subset.rs、reviewed.rs
│   │   │       └── reviewed/tests.rs
│   │   ├── normalize_newlines.rs
│   │   ├── normalize_newlines/undo.py
│   │   └── *.rs                        保留其余六个开发示例
│   └── tests/
│       ├── common/mod.rs               日常测试共用的辅助函数
│       ├── fixtures/、golden/           固定样本与对照基线
│       ├── index_real/                 main.rs、live_baseline.rs
│       └── *.rs                        日常集成测试
├── src-tauri/
│   ├── src/
│   │   ├── commands/
│   │   │   ├── mod.rs                  库操作、查询、编辑与调度
│   │   │   └── duplicates.rs           哈希控制、重复报告与导出
│   │   ├── desktop.rs                  应用状态、库连接、设置和报告缓存
│   │   ├── jobs/                       mod.rs、hash.rs、parse.rs
│   │   ├── tests/                      mod.rs、bindings.rs、library.rs、jobs.rs、reconnect.rs
│   │   ├── ipc.rs                      参数与错误协议
│   │   └── lib.rs、main.rs
│   ├── capabilities/、icons/
│   └── Cargo.toml、build.rs、tauri.conf.json、windows.manifest
├── ui/src/
│   ├── catalog/                        Catalog、Sidebar
│   ├── details/                        Details、ParsedFiles、parsed-files.css、SongSection
│   ├── editing/                        AssetEditor、EditHistory、DiscardDialog、editing.css
│   │   └── useEditGuard.ts             待交互测试覆盖后提取
│   ├── duplicates/                     Duplicates、DedupHashTask、DedupResults、duplicates.css
│   ├── generated/                      ts-rs 生成的类型
│   ├── CheckDialog.tsx、ReconnectDialog.tsx、useParseStatus.ts
│   ├── api.ts、presentation.ts
│   └── App.tsx、App.css、main.tsx、index.css
├── schemas/                            编译时嵌入核心库
├── tools/                              开发环境、基线导出和解析验证
├── docs/
│   ├── plan/                           PLAN.md、refactoring.md
│   ├── reviews/                        复核记录与编译时读取的清单
│   ├── screenshots/
│   └── *.md                            设计、规则与交接
├── archive/VmdManager/                 旧工具源码
├── Cargo.toml、Cargo.lock、rustfmt.toml
└── README.md、AGENTS.md、.gitattributes、.gitignore、.ignore
```

## 本地文件

`.local/` 保持一层分类，临时文件和日志都留在这里。[开发脚本](../../tools/local.ps1)只为当前 PowerShell 会话设置临时路径和缓存。源码历史交给 Git 管理，不再建立 `.local/history/`。未提交和未跟踪的修改需单独留意。

| 路径 | 用途与清理原则 |
|---|---|
| `.local/target/`、`.local/dist/` | Rust 和前端构建输出。发布版位于 `.local/target/release/kagura.exe`。清理前确认没有正在使用的程序。 |
| `.local/npm/`、`.local/vite/` | 按需生成的工具缓存，可重建。 |
| `.local/tmp/`、`.local/logs/` | 临时文件和日志，任务结束后按需清理。 |
| `.local/index/` | 示例程序的开发索引。重建会丢失缓存的计算结果，默认保留。 |
| `.local/tests/mini_library/` | 从固定样本复制的试写库，重跑开发脚本保留已有改动。 |
| `.local/reports/` | 本地评估和补丁。可复用的结论写入 `docs/`，不依赖本机补丁实施计划。 |

保留 `ui/node_modules/` 和 `src-tauri/gen/` 的工具默认位置。若后续增加 `tools/clean.ps1`，先列出将清理的路径，仅按选择清理临时文件、日志、缓存或构建产物。保护索引、试写库和报告，排除仓库外路径与重解析点。桌面设置、桌面索引和真实资产库均在清理范围之外。

## 实施顺序

### 1. 隔离真实库测试

将 `check_library.rs`、`manifest.rs`、`scan_layout.rs` 中的真实库用例与 `index_real.rs` 合入 `tests/index_real/main.rs`。把 `tests/common/live_baseline.rs` 移到同目录，仅由这一个目标编译。保留日常样本测试的入口。共用辅助函数放在 `tests/common/mod.rs`，由需要的测试通过 `mod common;` 引入，区分整树复制和按扫描清单复制。

迁移扫描用例时，将原来相对于 `scan_layout.rs` 的摘要路径改为 `include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/golden/scan_summary.json"))`。编译后核对基线引用的 `destination.jsonl` 和复核清单仍与原文件一致。

- 扫描测试目前缺少库根时直接返回，设置了库根就会扫描。统一把四项真实库检查标为 `#[ignore]`，显式运行时缺少非空 `KAGURA_LIBRARY` 应报错。
- 在 `tools/local.ps1` 中一并清空 `KAGURA_INDEX_HASH_SAMPLE`，避免会话沿用上次抽样设置。需要抽样时，按[交接记录](../handoff-20261222.md#复核真实库基线)在初始化后显式开启。
- 保留 `--test index_real` 和四个测试函数名。更新[索引测试说明](../core-design.md#37-index)，注明单选索引需要 `--exact real_index`。日常验证只列出忽略项。
- 为 `normalize_newlines` 示例启用 `test = true`，让工作区默认运行两个换行和防覆盖用例。将测试行为调整与文件搬移分开核对。

### 2. 归拢归档工具

将 `examples/apply_dup_merge.rs` 和 `examples/dup_merge/` 收到同名 Cargo 示例目录，按上图移除七处 `#[path]`。保留 `--example apply_dup_merge`、`test = true`、参数、日志位置、批次选择及撤回语义。同步更新[交接记录](../handoff-20261222.md)、[子集归档说明](../reviews/subset-20261220-applied.md)和[收尾说明](../reviews/closeout-20261222-applied.md)中的源码路径。

`closeout.rs`、`subset.rs`、`reviewed.rs` 和 `reviewed/tests.rs` 的目录深度会变。保留 `include_bytes!` 和 `include_str!` 的编译期嵌入方式，从包根拼接清单路径。归档程序校验原始字节的摘要，保留 JSON 路径、编码和换行。以收尾批次为例，编译后无需在运行时查找这份文件。

```rust
const DECISIONS: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../docs/reviews/closeout-20261222-decisions.json"
));
```

旧批次可能默认写入真实库，目录迁移只用临时样本测试验证。若以后新增批次，再考虑把报告结构、临时索引读取和复核逻辑从 `plan.rs` 拆出。

### 3. 拆分桌面测试

将 `src-tauri/src/tests.rs` 拆成 `src-tauri/src/tests/mod.rs` 和四个子模块，共用模拟窗口、IPC 调用和样本路径。四处 Box 清单引用合并为 `BOX_MANIFEST`，用 `include_bytes!` 在编译时嵌入。这里的 `CARGO_MANIFEST_DIR` 指向 `src-tauri/`，样本根相对路径为 `../crates/kagura-core/tests/fixtures/mini_library/`。

- 保留 `#[cfg(test)] mod tests` 和 `command_typescript` 名称。[类型生成脚本](../../ui/package.json)依赖 `--lib command_typescript`，筛选结果应恰好有一项。
- 先保证现有十项桌面测试全部可发现并通过，再补歌曲子素材、库检查、哈希暂停和取消的 IPC 用例。原生对话框与导出路径校验分开测试。

### 4. 整理核心库和桌面端依赖

| 调整 | 验收重点 |
|---|---|
| 把 `active_root` 从 `index/detail.rs` 移入 `index/paths.rs`，让解析和哈希任务直接使用路径校验。随后评估迁入 `IndexedEntry` 与 `indexed_path`。 | 保持 `Index` 对外方法、事务范围、文件归属和重解析点检查。 |
| 在 `manifest.rs` 提供只读的资产 ID 遍历入口，供校验、索引写入和归档计划复用。引用规则扩展后再考虑拆出 `manifest/references.rs`。 | 保留 `sets[i].motion[j]` 等字段路径。归档还核对预览、特效和授权文件，保留各自的文件检查规则。 |
| 将 `SavedReport` 和缓存命中判断交给 `Library`。输入和错误类型放到 `ipc.rs`，命令层保留线程调度和状态锁。 | 在锁外构建报告，回填前再次检查库根和修订号。核对前后端命令名、参数与返回类型。 |
| 将 `commands.rs` 和 `duplicates.rs` 归入 `commands/`，哈希与解析任务归入 `jobs/`。保留 `desktop.rs`，让打开和重连共用设置回滚、活动库及预览权限管理。 | 分别验证哈希暂停与取消、解析中断、切库、重连失败回滚及中断恢复。 |

移动命令时，在 [lib.rs](../../src-tauri/src/lib.rs) 的 `tauri::generate_handler!` 中直接注册定义模块的路径，如 `commands::duplicates::dedup_page`。同步更新 `tests/bindings.rs` 中 `ParseStatus`、`HashStatus`、`ExportedReport` 的导出路径和 `tests/jobs.rs` 对 `write_export` 的调用。用 IPC 测试核对移动前后的命令名和参数。

核心库保持独立于 Tauri。保留 `parse/`、`index/formats/`、`index/dedup/` 的分工。`index/relocate.rs` 负责索引事务，`txn/journal/relocation.rs` 负责编辑历史映射，保留原有锁和提交顺序。

### 5. 按功能整理前端

1. 将 `duplicates.css`、`editing.css` 的顶栏规则和 `parsed-files.css` 的底栏规则移回 `App.css`。把仅由 `Details` 使用的 `.edit-trigger` 放到详情样式旁。核对 740、700、650 像素断点的样式覆盖顺序。
2. 先迁移 `duplicates/`，再整理 `catalog/`、`editing/`、`details/`。专属样式随组件迁入。`App.tsx` 继续在 `App.css` 之后导入 `editing/editing.css`，确保 `.history-dialog` 和 `.discard-dialog` 仍能覆盖 `.check-dialog` 的宽度。保留 `api.ts`、`presentation.ts` 的共享入口和 `ui/src/generated/` 输出位置。
3. M4.4 增加 `details/SongSection.tsx`，承接歌曲素材分组和音频展示。解析进度刷新只更新技术信息，保留正在编辑的清单和 `base_hash`。
4. [前端工程](../../ui/package.json)目前没有交互测试脚本。本轮保持 `App.tsx` 中的编辑保护逻辑，不增加测试依赖。后续接入交互测试并将测试命令写入验收流程后，用模拟 Tauri 调用覆盖丢弃草稿、保存中关窗、重扫和切库，再抽取 `editing/useEditGuard.ts`。

## 验收方式

每一步独立验证，文件移动与行为调整分别审阅。按[开发规则](../../AGENTS.md)在仓库根目录的独立 PowerShell 会话运行以下命令。

```powershell
.\tools\local.ps1
npm.cmd --prefix ui run build
npm.cmd --prefix ui run lint
cargo test --locked --workspace
```

专项检查沿用同一会话。第一条命令只列出忽略项，完成第 1 步后应列出四项。第二条运行归档和换行示例的测试，第三条核对已有的 TypeScript 类型。前端构建和 lint 无法验证布局与交互，迁移组件时另用模拟数据核对窄屏工具栏、弹窗宽度、重复报告分页、暂停和续算。

```powershell
cargo test --locked -p kagura-core --test index_real -- --ignored --list
cargo test --locked -p kagura-core --example apply_dup_merge --example normalize_newlines
cargo test --locked -p kagura --lib command_typescript
```

2026-12-22 在独立副本试排过前两步。工作区基线为 85 项通过、3 项忽略。试排后 86 项通过、4 项忽略，原因是将一项静默返回的扫描测试改为忽略，同时纳入两项换行测试。归档示例的 8 项测试均通过。上述数字仅作为这次试排的对照，主工作区尚未应用这两项调整。
