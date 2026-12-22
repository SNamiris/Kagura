# Kagura 代码库重构计划

2026-12-22 · 本轮目录重构已完成 · [开发计划与里程碑](PLAN.md#6-里程碑) · [当前仓库结构](../core-design.md#2-仓库结构)

保留 `kagura-core`、`src-tauri` 和 `ui` 的边界。第 1～4 步和第 5 步的组件、样式迁移已完成。歌曲组件留给 [M4.4 歌曲视图](PLAN.md#m4-进度)，编辑保护逻辑留到前端交互测试就绪后再提取。仓库目录调整不涉及[资产库目录](PLAN.md#2-目录结构资产库规范已按此迁移完成)或真实资产搬迁。

## 预期目录

下图列出主要路径，标为「后续」的文件尚未创建。MCP 和 3D 预览暂不创建空目录。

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
│   │   │       ├── reviewed/tests.rs
│   │   │       └── closeout/recovery_tests.rs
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
│   │   ├── desktop.rs                  应用状态、库连接和设置
│   │   ├── desktop/reports.rs          报告缓存和分页
│   │   ├── jobs/                       mod.rs、hash.rs、parse.rs
│   │   ├── tests/                      mod.rs、bindings.rs、library.rs、jobs.rs、reconnect.rs
│   │   ├── ipc.rs                      参数与错误协议
│   │   └── lib.rs、main.rs
│   ├── capabilities/、icons/
│   └── Cargo.toml、build.rs、tauri.conf.json、windows.manifest
├── ui/tests/                           离线交互测试与模拟桌面接口
├── ui/src/
│   ├── catalog/                        Catalog、Sidebar、catalog.css、sidebar.css
│   ├── details/                        Details、ParsedFiles、details.css、parsed-files.css
│   │   └── SongSection.tsx             后续，随 M4.4 落地
│   ├── editing/                        AssetEditor、EditHistory、DiscardDialog、ReloadDialog、editing.css
│   │   └── useEditGuard.ts             后续，待交互测试覆盖后提取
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

重构当时，扫描、清单往返、一致性检查和索引检查集中在 `tests/index_real/main.rs`，同目录的 `live_baseline.rs` 仅由这一个目标编译。后续移除迁移快照后，入口调整为 [tests/index_real.rs](../../crates/kagura-core/tests/index_real.rs)。[共用辅助函数](../../crates/kagura-core/tests/common/mod.rs)负责整树复制，按扫描清单复制的测试仍使用自己的逻辑。

扫描摘要通过 `include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/golden/scan_summary.json"))` 嵌入。基线继续引用原有的 `destination.jsonl` 和复核清单。

- 四项真实库检查统一标为 `#[ignore]`。设置库根不会触发日常扫描，显式运行时缺少非空 `KAGURA_LIBRARY` 会报错。
- 在 `tools/local.ps1` 中一并清空 `KAGURA_INDEX_HASH_SAMPLE`，避免会话沿用上次抽样设置。需要抽样时，按[交接记录](../handoff-20261222.md#复核当前资产库)在初始化后显式开启。
- 保留 `--test index_real` 和四个测试函数名。单选索引需加 `--exact real_index`，见[索引测试说明](../core-design.md#37-index)。日常验证只列出忽略项。
- 为 `normalize_newlines` 示例启用 `test = true`，工作区默认运行换行转换和防覆盖两个用例。

### 2. 归拢归档工具

[归档入口](../../crates/kagura-core/examples/apply_dup_merge/main.rs)与子模块统一放在 `examples/apply_dup_merge/`，移除七处 `#[path]`。保留 `--example apply_dup_merge`、`test = true`、参数、日志位置、批次选择及撤回语义。对应说明见[交接记录](../handoff-20261222.md)、[子集归档说明](../reviews/subset-20261220-applied.md)和[收尾说明](../reviews/closeout-20261222-applied.md)。

`review_path!` 从 `CARGO_MANIFEST_DIR` 定位 `docs/reviews/`，由 `include_bytes!` 和 `include_str!` 在编译期嵌入清单。归档程序校验原始字节的摘要，保留 JSON 路径、编码和换行。

旧批次可能默认写入真实库，目录迁移只用临时样本测试验证。若以后新增批次，再考虑把报告结构、临时索引读取和复核逻辑从 `plan.rs` 拆出。

### 3. 拆分桌面测试

将 `src-tauri/src/tests.rs` 拆成 `src-tauri/src/tests/mod.rs` 和四个子模块，共用模拟窗口、IPC 调用和样本路径。四处 Box 清单引用合并为 `BOX_MANIFEST`，用 `include_bytes!` 在编译时嵌入。这里的 `CARGO_MANIFEST_DIR` 指向 `src-tauri/`，样本根相对路径为 `../crates/kagura-core/tests/fixtures/mini_library/`。

- 保留 `#[cfg(test)] mod tests` 和 `command_typescript` 名称。[类型生成脚本](../../ui/package.json)依赖 `--lib command_typescript`，筛选结果应恰好有一项。
- 保留原有十项桌面测试。新增歌曲子素材、库检查、哈希暂停和取消的 IPC 用例，以及报告缓存回填测试。复查后将暂停和取消测试改为控制实际工作线程，核对停止信号、命令优先级和最终状态。

### 4. 整理核心库和桌面端依赖

| 调整 | 验收重点 |
|---|---|
| `active_root`、`IndexedEntry` 和 `indexed_path` 统一在 [index/paths.rs](../../crates/kagura-core/src/index/paths.rs) 中维护，解析和哈希任务直接使用路径校验。 | 保持 `Index` 对外方法、事务范围、文件归属和重解析点检查。 |
| 在 `manifest.rs` 提供只读的资产 ID 遍历入口，供校验、索引写入和归档计划复用。引用规则扩展后再考虑拆出 `manifest/references.rs`。 | 保留 `sets[i].motion[j]` 等字段路径。归档还核对预览、特效和授权文件，保留各自的文件检查规则。 |
| 将 `SavedReport` 和缓存命中判断交给 `Library`，实现位于 [desktop/reports.rs](../../src-tauri/src/desktop/reports.rs)。输入和错误类型放到 `ipc.rs`，命令层保留线程调度和状态锁。 | 在锁外构建报告，回填前再次检查连接、库根和修订号。核对翻页、切换视图及导出使用同一份报告。 |
| 将 `commands.rs` 和 `duplicates.rs` 归入 `commands/`，哈希与解析任务归入 `jobs/`。保留 `desktop.rs`，让打开和重连共用设置回滚、活动库及预览权限管理。 | 分别验证哈希暂停与取消、解析中断、切库、重连失败回滚及中断恢复。 |

[lib.rs](../../src-tauri/src/lib.rs) 的 `tauri::generate_handler!` 直接注册定义模块的路径，如 `commands::duplicates::dedup_page`。`tests/bindings.rs` 从新路径导出 `ParseStatus`、`HashStatus`、`ExportedReport`。`open_library` 的 `restore` 仍可省略，类型错误时统一返回含 `code` 和 `message` 的 `invalid_argument` 错误。

核心库保持独立于 Tauri。保留 `parse/`、`index/formats/`、`index/dedup/` 的分工。`index/relocate.rs` 负责索引事务，`txn/journal/relocation.rs` 负责编辑历史映射，保留原有锁和提交顺序。

### 5. 按功能整理前端

1. 将 `duplicates.css`、`editing.css` 的顶栏规则和 `parsed-files.css` 的底栏规则移回 `App.css`。把仅由 `Details` 使用的 `.edit-trigger` 放到详情样式旁。核对 740、700、650 像素断点的样式覆盖顺序。
2. 先迁移 `duplicates/`，再整理 `catalog/`、`editing/`、`details/`。专属样式随组件迁入。`App.tsx` 继续在 `App.css` 之后导入 `editing/editing.css`，确保 `.history-dialog` 和 `.discard-dialog` 仍能覆盖 `.check-dialog` 的宽度。保留 `api.ts`、`presentation.ts` 的共享入口和 `ui/src/generated/` 输出位置。
3. M4.4 增加 `details/SongSection.tsx`，承接歌曲素材分组和音频展示。解析进度刷新只更新技术信息，保留正在编辑的清单和 `base_hash`。
4. [前端工程](../../ui/package.json)使用 Node 内置测试运行器和隔离的浏览器配置验证生产构建。模拟 Tauri 接口覆盖草稿冲突、重载、启动重试及报告分页。后续补齐保存中关窗、重扫和切库的交互用例，再抽取 `editing/useEditGuard.ts`。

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

前端构建完成后，运行 `npm.cmd --prefix ui run test:ui`。脚本在 Windows 上自动查找 Chrome 或 Edge，也可用 `BROWSER_BIN` 指定浏览器可执行文件。测试只加载本地构建和模拟接口，临时配置写在 `.local/tmp/`，结束后自动清理。

### 本轮验证记录

- Rust 工作区测试 92 项通过、4 项真实库检查忽略。重构前报告 85 项通过、3 项忽略。原来缺少库根时直接返回的扫描用例改为忽略，两项换行测试纳入默认运行。另新增五项桌面测试和一项引用遍历测试。
- 前端构建、lint、Rust 格式检查和 Clippy 全部通过。23 个前端调用与桌面注册的命令名一致，类型导出检查命中一项，生成文件保持不变。
- 用模拟 Tauri 数据在 1280、741、740、701、700、651、650 像素宽度下核对了工具栏和底栏、弹窗宽度、报告翻页、暂停续算、取消和编辑草稿。未连接真实资产库或桌面索引。

### 复查修复与回归验证

- **切库与重定向**　[恢复用例](../../src-tauri/src/tests/reconnect.rs)覆盖普通切库中断、显式重定向中断、无有效操作记录和日志锁失败。切换到内容相同的副本后，原库仍能撤回原来的修改。[事务用例](../../crates/kagura-core/tests/edit_manifest.rs)验证扫描后读到损坏的待恢复记录时仍保留原库索引。
- **归档撤回**　[收尾回归](../../crates/kagura-core/examples/apply_dup_merge/plan/closeout/recovery_tests.rs)用合成负载演练全部 97 步，日志摘要与交接记录一致。覆盖首次写回后和首次记账后中断、部分归档、日志异常，以及预检后新增文件。
- **报告与后台任务**　[桌面测试](../../src-tauri/src/tests/jobs.rs)覆盖同路径重开后旧报告迟到、分页与导出、哈希失败后已提交进度、重扫清除错误、后台任务运行时尝试切库，以及暂停和取消的最终状态。
- **界面**　[离线场景](../../ui/tests/scenarios.js)覆盖冲突读取失败、取消、放弃或保留草稿、合并标签、主动重载、后台解析、解析错误字号、启动重试和报告翻页。

修复后 Rust 工作区 107 项通过，含 25 项桌面测试。桌面测试串行复跑通过。4 项真实库检查只列出名称。前端 11 项离线交互测试、构建、lint、Rust 格式检查和 Clippy 均通过。
