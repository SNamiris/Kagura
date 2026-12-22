# Kagura 仓库目录结构

2026-12-22 · 按重构和复查修复后的代码整理。下图列出主要目录与入口，省略部分同级文件。资产文件夹的命名和层级另见[资产库目录规范](plan/PLAN.md#2-目录结构资产库规范已按此迁移完成)。

[按功能查代码](#按功能查代码) · [测试与开发工具](#测试与开发工具) · [本地文件](#本地文件) · [文档与归档](#文档与归档)

## 目录总览

```text
Kagura/
├── Cargo.toml                          Rust 工作区
├── Cargo.lock                          锁定的 Rust 依赖
├── rustfmt.toml
├── .cargo/config.toml                  Cargo 构建输出位置
├── crates/kagura-core/
│   ├── Cargo.toml
│   ├── src/
│   │   ├── lib.rs                      核心库公开模块
│   │   ├── consts.rs
│   │   ├── naming.rs                   Windows 名称和相对路径规则
│   │   ├── layout.rs                   根据资产 key 计算目录
│   │   ├── manifest.rs                 清单读写、识别与引用遍历
│   │   ├── schema.rs                   内嵌 schema 和离线校验
│   │   ├── scan.rs                     只读扫描与文件盘点
│   │   ├── check.rs                    一致性检查与诊断
│   │   ├── index/
│   │   │   ├── mod.rs                  索引连接与事务
│   │   │   ├── schema.sql              SQLite 表、索引与触发器
│   │   │   ├── store.rs                全量重建和增量更新
│   │   │   ├── query.rs                搜索、筛选和统计
│   │   │   ├── detail.rs               详情、预览图和清单刷新
│   │   │   ├── paths.rs                当前库根和文件归属检查
│   │   │   ├── relocate.rs             核验搬迁目标并更新索引绑定
│   │   │   ├── relocate/tests.rs       库根重定向测试
│   │   │   ├── formats/                解析队列与结果缓存
│   │   │   ├── hash.rs                 BLAKE3 计算与缓存
│   │   │   ├── hash/parallel.rs        并行读取与进度
│   │   │   └── dedup/                  文件分组、资产集合比较和报告
│   │   ├── parse/                      PMX、PMD、VMD 格式解析
│   │   └── txn/
│   │       ├── mod.rs                  清单编辑、恢复和撤回
│   │       ├── patch.rs                限定可写字段并保留无关内容
│   │       ├── journal.rs              编辑日志和操作锁
│   │       ├── journal/relocation.rs   搬迁后的编辑记录归属
│   │       └── journal/relocation/tests.rs
│   ├── examples/
│   │   ├── common/mod.rs               开发示例共用的索引路径
│   │   ├── apply_dup_merge/            已复核批次的归档和撤回
│   │   │   ├── main.rs                 命令行入口
│   │   │   ├── journal.rs              批次日志、预检和逆序撤回
│   │   │   ├── plan.rs                 共用计划逻辑
│   │   │   ├── plan/                   reviewed、subset 和 closeout 批次
│   │   │   │   ├── reviewed/tests.rs
│   │   │   │   └── closeout/recovery_tests.rs
│   │   │   └── tests.rs                共用归档与撤回测试
│   │   ├── normalize_newlines.rs       清单换行规范化
│   │   └── normalize_newlines/undo.py  按日志恢复换行
│   └── tests/
│       ├── common/mod.rs               集成测试共用辅助函数
│       ├── fixtures/                    样本和 mini_library/
│       ├── golden/                      初始命名、目录和扫描对照数据
│       └── index_real/                  四项真实库检查与分批基线
├── src-tauri/
│   ├── Cargo.toml
│   ├── build.rs
│   ├── tauri.conf.json                 前端构建入口、窗口与资源协议
│   ├── capabilities/                   桌面权限配置
│   ├── icons/
│   ├── windows.manifest
│   └── src/
│       ├── main.rs                     进程入口
│       ├── lib.rs                      Tauri 初始化和命令注册
│       ├── ipc.rs                      参数、筛选条件与错误协议
│       ├── commands/
│       │   ├── mod.rs                  库操作、查询、检查、编辑和任务调度
│       │   └── duplicates.rs           哈希控制、报告分页与导出
│       ├── desktop.rs                  设置、活动库、切库恢复和预览权限
│       ├── desktop/reports.rs          报告缓存与当前浏览版本
│       ├── jobs/                       hash.rs、parse.rs 后台任务
│       └── tests/                      模拟窗口、命令测试和类型核对
├── ui/
│   ├── package.json                    构建、检查、类型生成与离线测试脚本
│   ├── package-lock.json
│   ├── vite.config.ts
│   ├── src/
│   │   ├── main.tsx                    React 入口
│   │   ├── App.tsx                     页面状态、库切换与离开编辑保护
│   │   ├── App.css                     主界面和公共弹窗样式
│   │   ├── index.css                   全局样式
│   │   ├── api.ts                      调用 Tauri 命令
│   │   ├── presentation.ts             共享展示格式
│   │   ├── useParseStatus.ts           解析状态订阅
│   │   ├── CheckDialog.tsx             库检查
│   │   ├── ReconnectDialog.tsx         重定向库根
│   │   ├── catalog/                    列表、网格、侧栏和筛选
│   │   ├── details/                    资产详情、歌曲素材和解析结果
│   │   ├── editing/                    编辑器、冲突重载、放弃确认和历史
│   │   ├── duplicates/                 重复报告、分组结果和哈希进度
│   │   └── generated/                  从 Rust 导出的 TypeScript 类型
│   └── tests/                          离线运行器、模拟桌面接口和交互场景
├── schemas/                            JSON Schema 源文件
├── tools/                              开发环境、基线导出和解析对照
├── docs/
│   ├── repository-structure.md         本文
│   ├── core-design.md                  核心库行为和测试依据
│   ├── ui.md                           界面操作与命令
│   ├── handoff-20261222.md             交接、批次撤回和真实库验证
│   ├── classification-rules.md         资产归类与元数据复核规则
│   ├── import-design.md                Inbox 导入设计
│   ├── mcp-design.md                   MCP 工具设计
│   ├── plan/                           进行中的开发计划
│   │   └── PLAN.md
│   ├── archive/                        已完成的计划和归档索引
│   │   ├── PLAN.md                     导航页，保留原计划的链接入口
│   │   └── refactoring.md              目录重构与验收记录原文
│   ├── reviews/                        资产复核报告、批次决定和路径对照
│   └── screenshots/                    桌面界面截图
├── archive/VmdManager/                 旧版工具源码
├── .local/                             本地生成物，Git 忽略
├── .gitattributes                      文本换行和二进制文件规则
├── .gitignore                          Git 忽略规则
├── .ignore                             源码搜索排除 .local/
├── AGENTS.md                           开发规则与资产边界
└── README.md                           项目入口和验证命令
```

## 按功能查代码

[Cargo 工作区](../Cargo.toml)包含 `kagura-core` 和 `src-tauri`。前端通过 [api.ts](../ui/src/api.ts) 调用 [lib.rs](../src-tauri/src/lib.rs) 注册的命令。桌面端管理应用状态、系统对话框和后台任务，核心库独立于 Tauri。

| 要查的问题 | 界面或桌面入口 | 核心实现 |
|---|---|---|
| 搜索、筛选和详情 | [目录浏览](../ui/src/catalog/) · [详情](../ui/src/details/Details.tsx) · [查询命令](../src-tauri/src/commands/mod.rs) | [查询](../crates/kagura-core/src/index/query.rs) · [详情](../crates/kagura-core/src/index/detail.rs) |
| 打开、切换或重定向库根 | [重定向对话框](../ui/src/ReconnectDialog.tsx) · [桌面状态](../src-tauri/src/desktop.rs) | [索引重定向](../crates/kagura-core/src/index/relocate.rs) · [历史归属](../crates/kagura-core/src/txn/journal/relocation.rs) |
| 保存冲突、重载和撤回 | [编辑器和弹窗](../ui/src/editing/) · [离开编辑保护](../ui/src/App.tsx) | [编辑事务](../crates/kagura-core/src/txn/mod.rs) · [编辑日志](../crates/kagura-core/src/txn/journal.rs) |
| 模型或动作读数异常 | [解析详情](../ui/src/details/ParsedFiles.tsx) · [解析任务](../src-tauri/src/jobs/parse.rs) | [文件解析](../crates/kagura-core/src/parse/) · [结果缓存](../crates/kagura-core/src/index/formats/) |
| 哈希进度、重复分组、分页和导出 | [报告界面](../ui/src/duplicates/) · [哈希任务](../src-tauri/src/jobs/hash.rs) · [报告缓存](../src-tauri/src/desktop/reports.rs) | [并行哈希](../crates/kagura-core/src/index/hash/parallel.rs) · [重复分析](../crates/kagura-core/src/index/dedup/) |

各功能的专属样式与组件放在同一目录。桌面命令类型变动时，先核对 [bindings.rs](../src-tauri/src/tests/bindings.rs)，用 `npm.cmd --prefix ui run types:generate` 更新 [generated/](../ui/src/generated/)，生成结果随代码提交。

## 测试与开发工具

- [核心库集成测试](../crates/kagura-core/tests/)使用固定样本与临时副本。[真实库检查](../crates/kagura-core/tests/index_real/main.rs)默认忽略，基线由 [live_baseline.rs](../crates/kagura-core/tests/index_real/live_baseline.rs) 在初始对照数据上叠加已复核批次。
- [桌面测试](../src-tauri/src/tests/)按 `library.rs`、`reconnect.rs`、`jobs.rs`、`bindings.rs` 分工。共用模拟窗口和 IPC 调用放在 `mod.rs`。
- [前端离线测试](../ui/tests/)由 `run.js` 加载生产构建，`desktop.js` 模拟 Tauri，`scenarios.js` 验证交互。运行顺序见[日常验证](../README.md#日常验证)。
- [开发示例](../crates/kagura-core/examples/)包含 `check_library`、`build_index`、`parse_library`、`hash_library`、`hash_bench` 和 `duplicate_report`。[工具脚本](../tools/)提供环境初始化、导出对照数据和解析验证。
- [批次归档工具](../crates/kagura-core/examples/apply_dup_merge/main.rs)与桌面编辑器使用不同的日志和撤回入口。旧批次默认写入真实库，预演必须显式指定 `--root` 和 `--dry-run`，详见[交接记录](handoff-20261222.md#资产归档与撤回)。

## 本地文件

[tools/local.ps1](../tools/local.ps1) 只设置当前 PowerShell 会话。[Cargo](../.cargo/config.toml)、[Vite](../ui/vite.config.ts) 和 [Tauri](../src-tauri/tauri.conf.json) 的构建路径相互对应。以下路径相对于仓库根目录，按需创建。

| 路径 | 内容与保留原则 |
|---|---|
| `.local/target/`、`.local/dist/` | Rust 和前端构建输出，可重新构建。发布版为 `.local/target/release/kagura.exe`。 |
| `.local/npm/`、`.local/vite/` | 工具缓存，可重新生成。 |
| `.local/tmp/`、`.local/logs/` | 临时文件和日志。 |
| `.local/index/index.sqlite` | 开发示例共用的索引，重建会丢失缓存的计算结果。 |
| `.local/tests/mini_library/` | 试写副本。已有副本会保留，固定样本在 [fixtures/mini_library/](../crates/kagura-core/tests/fixtures/mini_library/)。 |
| `.local/reports/` | 本地评估与报告，长期需要的结论整理到 `docs/`。 |

Git 和源码搜索都忽略 `.local/`。源码历史由 Git 管理。依赖目录 `ui/node_modules/` 和 Tauri 的 `src-tauri/gen/` 保持工具默认位置。

桌面设置、索引和编辑日志位于 `%APPDATA%\Kagura\`。桌面库根由 `settings.json` 决定，设置 `KAGURA_LIBRARY` 不会切换桌面库。

## 文档与归档

- [开发计划](plan/PLAN.md)记录当前里程碑与待办。[归档索引](archive/PLAN.md)收录已完成的计划，包括[本轮目录重构](archive/refactoring.md)。
- [核心库设计](core-design.md)说明数据、索引和事务。[界面说明](ui.md)列出交互和桌面命令。[MCP](mcp-design.md) 与 [Inbox 导入](import-design.md)仍在设计阶段。
- [资产复核记录](reviews/)保留归档依据。部分 JSON 由 Rust 归档工具和真实库测试在编译时直接读取，移动时需同步核对引用。
- [根目录的 archive/VmdManager](../archive/VmdManager/)保存旧工具源码。资产原件及撤回日志保存在资产库的 `_Duplicates` 和 `_design\migration_runs` 下，见[归档与撤回](handoff-20261222.md#资产归档与撤回)。
