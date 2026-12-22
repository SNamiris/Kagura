# Kagura（神楽）

本地 MMD / 3D 资产的整理、浏览与简单预览工具。一个文件夹 = 一份资产，记录写在 `_asset.manifest.json`。

- [开发规则](AGENTS.md) · [2026-12-22 交接与测试基线](docs/handoff-20261222.md)
- [开发计划与里程碑](docs/plan/PLAN.md) · [代码库重构计划与预期目录](docs/plan/refactoring.md)
- 核心库设计：[docs/core-design.md](docs/core-design.md)
- MCP 设计：[docs/mcp-design.md](docs/mcp-design.md)
- [资产归类与元数据复核](docs/classification-rules.md) · [Inbox 导入设计](docs/import-design.md) · [15 组同名歌复核](docs/reviews/song-dups-20261124.md)

## 结构

```
crates/kagura-core   核心库（命名、路径、manifest、schema 校验）
src-tauri            Tauri 2 桌面应用
ui                   React + TypeScript 资产浏览界面
schemas              JSON Schema 2020-12（编译进 kagura-core）
archive/VmdManager   旧工具的代码，仅留档
.local               本地构建、测试副本、开发索引和临时文件，Git 忽略
```

## 开发

需要 Rust 1.90+（锁定的 Tauri 2 要求 1.90，`rusqlite` 要求 1.89），以及 Tauri 2 的 Windows 依赖（WebView2、MSVC 生成工具）。

在仓库根目录打开独立的 PowerShell 会话。先运行 [tools/local.ps1](tools/local.ps1)，脚本仅配置当前会话，保留已经存在的测试库副本。

```powershell
.\tools\local.ps1
cargo test -p kagura-core            # 核心库测试，含与 Python 版的 schema 对照
cargo install tauri-cli --version "^2" --locked
npm --prefix ui ci                   # 安装锁定的前端依赖
cargo tauri dev                      # 在 src-tauri 上层目录运行
```

运行 `cargo tauri build --no-bundle --ci -- --locked` 生成 `.local/target/release/kagura.exe`。测试库位于 `.local/tests/mini_library`，开发示例默认使用 `.local/index/index.sqlite`。桌面应用继续使用用户配置目录中的设置和索引。首次启动、重定向库根、搜索筛选和资产详情见[界面说明](docs/ui.md)。

`schemas/` 从 `G:\MMD\_design\schemas` 复制，以后以仓库里的为准。
