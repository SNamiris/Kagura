# Kagura 开发规则

- 本地生成物放在 Git 忽略的 `.local/`，检索源码时排除此目录。开发索引放在 `.local/index/`，临时文件和日志分别放在 `.local/tmp/`、`.local/logs/`。

## 资产安全

- 试写使用 `.local/tests/mini_library` 副本。日常测试不切换桌面库、不改动真实资产或桌面索引。
- 桌面应用读取 `%APPDATA%\Kagura\settings.json` 中的库根，`KAGURA_LIBRARY` 不会改变它。
- `apply_dup_merge` 旧批次默认写入真实库。预演必须显式指定 `--root` 和 `--dry-run`。归档与撤回见[交接记录](docs/handoff-20261222.md)。

## 构建与测试

在仓库根目录打开独立的 PowerShell 会话，按顺序运行。

```powershell
.\tools\local.ps1
npm.cmd --prefix ui run build
npm.cmd --prefix ui run lint
cargo test --locked --workspace
```

发布版用 `cargo tauri build --no-bundle --ci -- --locked` 构建，输出到 `.local/target/release/kagura.exe`。
