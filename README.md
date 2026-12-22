# Kagura（神楽）

本地 MMD / 3D 资产的整理、浏览与简单预览工具。一个文件夹 = 一份资产，记录写在 `_asset.manifest.json`。

- [开发规则](AGENTS.md) · [2026-12-22 交接与测试基线](docs/handoff-20261222.md)
- [开发计划与里程碑](docs/plan/PLAN.md) · [仓库目录结构](docs/repository-structure.md) · [重构计划与验收记录（已归档）](docs/archive/refactoring.md)
- [核心库设计](docs/core-design.md) · [桌面界面与命令](docs/ui.md) · [MCP 设计草案](docs/mcp-design.md)
- [资产归类与元数据复核](docs/classification-rules.md) · [Inbox 导入设计](docs/import-design.md) · [15 组同名歌复核](docs/reviews/song-dups-20261124.md)

## 结构

[按功能查代码](docs/repository-structure.md#按功能查代码) · [本地文件与保留原则](docs/repository-structure.md#本地文件)

```
crates/kagura-core   清单、扫描与校验、索引、解析、去重、编辑与撤回
src-tauri            Tauri 2 桌面应用，管理库连接、命令、后台任务与报告缓存
ui                   React + TypeScript 界面及离线交互测试
schemas              JSON Schema 2020-12（编译进 kagura-core）
docs                 设计与交接、进行中的计划、计划归档和资产复核记录
tools                本地开发环境和解析抽样验证
archive/VmdManager   旧工具的代码，仅留档
.local               本地构建、测试副本、开发索引和临时文件，Git 忽略
```

## 开发

需要 Rust 1.90+、Node.js 和 npm，以及 Tauri 2 的 Windows 依赖（WebView2、MSVC 生成工具）。

在仓库根目录打开独立的 PowerShell 会话。先运行 [tools/local.ps1](tools/local.ps1)，脚本仅配置当前会话，保留已有测试库副本。首次安装前端依赖或锁文件变动时，在初始化后运行 `npm.cmd --prefix ui ci`。

### 日常验证

```powershell
.\tools\local.ps1
npm.cmd --prefix ui run build
npm.cmd --prefix ui run lint
cargo test --locked --workspace
npm.cmd --prefix ui run test:ui
```

工作区测试默认跳过三项[真实库检查](docs/handoff-20261222.md#复核当前资产库)。手动运行时，测试读取指定库的现有清单，在临时目录建索引。[离线交互测试](docs/ui.md#离线交互测试)用 Chrome 或 Edge 加载刚构建的界面和模拟接口。试写副本位于 `.local/tests/mini_library`，开发示例默认使用 `.local/index/index.sqlite`。

### 桌面应用

首次使用可运行 `cargo install tauri-cli --version "^2" --locked`。在仓库根目录运行 `cargo tauri dev` 启动开发版，或运行 `cargo tauri build --no-bundle --ci -- --locked` 生成 `.local/target/release/kagura.exe`。

桌面应用读取 `%APPDATA%\Kagura\settings.json` 中的库根。设置 `KAGURA_LIBRARY` 不会让桌面应用切到试写副本。首次启动、重定向库根、搜索筛选和资产详情见[界面说明](docs/ui.md)。

`schemas/` 从 `G:\MMD\_design\schemas` 复制，以后以仓库里的为准。
