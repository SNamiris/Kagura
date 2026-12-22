# Kagura（神楽）开发计划

> 2026-12-22 更新 · M3 与 M4.1～4.3 已完成，下一项是 [M4.4 歌曲视图](#m4-进度)。

[当前仓库结构](../repository-structure.md) · [桌面界面](../ui.md) · [开发与验证](../../README.md#开发) · [重构验收记录](../archive/refactoring.md#复查修复与回归验证)

---

## 1. 定位

Kagura 是资产的**货架和试衣间**：把本地的模型、场景、动作套装按「一个文件夹 = 一份资产」整理好，方便批量浏览、筛选、简单预览，选好后交给 MMD / Blender / UE5 使用。

**做什么**
- 按文件夹扫描、建索引，读取 `_asset.manifest.json`
- 批量浏览：缩略图、标签、作者、类型筛选，收藏、评分、简评
- 简单预览：模型转一圈、动作配默认模型播放、音频试听
- 内容去重（BLAKE3）
- 送出：在资源管理器里打开、复制路径、在 Blender 中打开
- 管理 Mod 工程（游戏 / Mod），关联资产库里的原模型

**不做什么**
- 不做组合与兼容修复：这些在 Blender / UE5 里做
- 不管理渲染参数：Blender、UE5 的渲染设置留在各自软件里
- 不管理 MME / ray-mmd：MMD 9.32（2019）和 MME 0.37（2014）早已停更，效果只能在 MMD 里用。独立的 Effects 目录已于 2026-11-24 删除；场景自带的 MME（如镜面）留在场景文件夹里，作为场景的一部分，记在 `bundled_effects`
- 不复制、不搬动原件：就地建索引

**设计原则**
- 文件夹 + JSON 是唯一的原始数据，SQLite 只是索引，坏了可以重建
- 资产之间用 ULID 关联，不依赖路径
- 文件夹名由 key 生成，不手写；key 与文件夹名必须一致
- 每份资产根目录放一个 `_asset.manifest.json`（歌也一样，靠 `type` 区分）；内容必须有 `"format": "kagura-asset-manifest"`，版本看 `schema`。`format` 永远不改
- 扫描仅在预期层级识别资产清单，检查格式、schema 和目录对应的类型。同名外来文件会被跳过并记录，原作自带的 `info.json` 保持原样。导入冲突的处理见 [M6 导入设计](../import-design.md)。
- 主名保持引擎中立，各引擎支持做成模块，以后重心转向 UE5 也不用改名

---

## 2. 目录结构（资产库规范，已按此迁移完成）

下图以 2026-12-22 交接时的库根为例。代码库目录见[仓库结构](../repository-structure.md)。手动搬迁整库后可用[重定向库根](../ui.md#重定向库根)保留缓存与编辑历史。

```
G:\MMD\
├── Library\
│   ├── Models\
│   │   ├── Characters\<作者>\<模型名>\
│   │   └── Props\<作者>\<物品名>\
│   ├── Stages\<作者>\<场景名>\              (含天空球、HDRI；自带的 MME 留在场景内)
│   ├── Motions\
│   │   ├── <歌名(版本)>_<作曲者>\
│   │   │   ├── _asset.manifest.json        (type=song)
│   │   │   ├── _audio\ _docs\ _lyrics\ _archive_attachments\   (保留目录，没有 manifest)
│   │   │   ├── <类型>_<作者>[_<后缀>]\     (motion / face / lip / camera / pack / pose)
│   │   │   └── 歌目录下也可直接放 readme 类文本
│   │   └── _General\
│   │       ├── <类型>_<作者>[_<后缀>]\     (不属于任何歌的通用动作、姿势)
│   │       └── _audio\                     (通用 BGM、音效)
│   └── _index\authors.json                 (作者别名表)
├── Projects\<游戏名>\<Mod名>\               (_game.json / project.json / work / release)
├── Inbox\                                   (待整理、待 agent 归类；_notes 放旧笔记)
├── Archives\                                (原始压缩包)
├── Tools\                                   (PmxEditor、mmd_tools、MME 本体、教程)
├── _Duplicates\                             (按批次保存已归档的原件，撤回时需要)
└── _design\                                 (schema、提示词、迁移脚本与运行记录)
```

**规则摘要**
- 模型的唯一 key = 作者 + 模型名（不是角色名）。小改动（颜色、饰品、版本、物理、尺寸）作为 `variants`；体型、拓扑或角色变了就新建；别人改的模型新建在改模者名下，并用 `derived_from` 关联原模型。
- 模型只分 角色 / 物品 两类，往下用 `series`、`character`、`tags` 筛选，不再分文件夹。
- 场景沿用「作者 / 名称」，作者不明写 `_Unknown`。天空球（PMX）和 HDRI（.hdr/.exr，Blender / UE5 环境光用）都算场景，用 `kind` 区分，不另开目录。
- 歌的 key = 歌名 + 版本 + 作曲者（不含歌手）。short / full / remix、或剪辑长度差 20 秒以上的，算不同的歌，用 `edition` 区分（如 `RL Grime Remix`、`53s`），并用 `related` 互相关联；只差几秒或换歌手是同一首歌下的不同音频，用 `offset_frames` 对齐。
- 作曲者只填有依据的（readme、音频文件名），不凭记忆补；不明写 `_Unknown`。
- 同名、同版本的歌只保留一首：素材合并到同一个歌目录，完全相同的文件移到 `_Duplicates`，信息更全的一份保留。
- 歌下的素材按「类型_作者[_后缀]」一级；作者整套发布的用 `pack` 不拆；只有第 0 帧的 VMD 算 `pose`。音频统一放歌的 `_audio`。
- 名称保留原文，非法字符替换为 `_`，去掉首尾的点和空格。名称按 40 个 UTF-16 单元截断，版本和后缀按 24 个单元截断。设备名例外见[命名规则](../core-design.md#31-naming)。库检查按含根目录的完整路径核对 240 个单元的上限。
- 同一作者统一写法，旧写法记进 `_index\authors.json`。

---

## 3. 数据格式

资产记录使用 JSON Schema 2020-12，以仓库里的 [schemas](../../schemas/) 为准。

| 文件 | 内容 |
|---|---|
| common | format（必填，固定值）、schema、id(ULID)、作者、来源、结构化授权、标签、评分、变体、部件 |
| model | kind(character/prop)、series、character、derived_from、variants、tech、mod_base |
| stage | kind(stage / skydome 天空球 PMX / hdri 环境贴图 .hdr/.exr)、variants 或 parts、bundled_effects、scale、requires |
| song | key(title/edition/composer)、title_alias、audio(+offset_frames)、related、sets(常用组合) |
| motion_part | key(part+author+suffix)、song、files(role/variant/made_for)、required_morphs |
| project / game | Mod 工程与游戏信息，base_assets 用 id 引用资产 |
| aliases | 作者、歌名、作曲者别名表 |

effect 类型已于 2026-11-24 停用，schema 已删除。

---

## 4. 系统结构

| 已实现 | 职责 |
|---|---|
| [前端](../../ui/src/) | `catalog/` 浏览与筛选，`details/` 详情与解析结果，`editing/` 草稿和撤回，`duplicates/` 哈希进度与重复报告。通过 `api.ts` 调用桌面命令。 |
| [桌面端](../../src-tauri/src/) | `commands/` 接收请求，`ipc.rs` 统一参数和错误，`desktop.rs` 管理库连接与设置，`desktop/reports.rs` 管理报告缓存，`jobs/` 调度解析和哈希任务。 |
| [核心库](../../crates/kagura-core/src/) | 校验清单、路径和引用。`parse/` 读取模型与动作，`index/` 维护 SQLite 索引、文件摘要与重复分组，`txn/` 处理单份清单编辑和撤回。 |

**技术选型**
- 桌面壳：**Tauri**（Rust 后端 + Web 前端），已定。Rust 生态有 BLAKE3、SQLite、JSON Schema 校验
- 前端：React + TypeScript + Vite，虚拟列表 / 网格使用 TanStack Virtual
- 目前显示已有预览图。M4.5 计划用 babylon-mmd 做模型预览，动作、镜头和音频播放留到 M5。
- 索引：SQLite + FTS5（日文、中文全文搜索）
- 已实现 PMX、PMD 和 VMD 流式解析。读取 readme 文本属于后续 [MCP 查询工具](../mcp-design.md#31-r查询)的规划。
- 整理协作计划通过 [MCP 服务](../mcp-design.md)让外部 agents 查库、归类和提交元数据草稿。Kagura 本身不调用 LLM，负责校验、预检、执行、记日志和撤回。除符合自动执行条件的低风险草稿外，执行前均须用户确认。
- [Cargo 工作区](../../Cargo.toml)要求 Rust 1.90+。依赖与特性见[核心库设计](../core-design.md#4-依赖)，实际版本见 [Cargo.lock](../../Cargo.lock)。
- 用 Python 迁移工具导出的 7,105 个名称、8,824 条初始目录映射做对照。后续归档变更由[真实库测试基线](../../crates/kagura-core/tests/index_real/live_baseline.rs)按批次叠加。

---

## 5. 功能清单与优先级

下表列出产品目标。已交付范围见[里程碑](#6-里程碑)和[当前界面能力](../ui.md)。

| 优先级 | 功能 |
|---|---|
| P0 | 扫描 Library，读取 _asset.manifest.json，建 SQLite 索引 |
| P0 | 资产列表：缩略图网格、按类型 / 作者 / 标签 / 系列筛选、搜索 |
| P0 | 详情页：元数据、变体、授权、readme，打开所在文件夹 |
| P0 | 编辑 _asset.manifest.json（标签、评分、简评、来源链接），带 schema 校验 |
| P1 | PMX / PMD / VMD 解析，模型技术信息、目标模型、帧数和所需表情进入索引缓存 |
| P1 | BLAKE3 去重，重复报告（排除场景自带的 MME 控制器这类配件） |
| P1 | 歌曲视图：一首歌下的动作 / 表情 / 镜头 / 音频、常用组合 sets、相关版本 related |
| P1 | 模型 3D 预览（旋转、切换变体） |
| P2 | 动作预览：默认模型或选中模型播放 VMD + 镜头 + 音频 |
| P2 | 选择时的兼容提示（只提示，不修复）：缺多少表情、骨骼是否标准 |
| P2 | Projects 视图：游戏 / Mod，关联原模型；发布前检查授权 |
| P2 | 「在 Blender 中打开」（mmd_tools 脚本导入） |
| P2 | MCP 服务（只读）：搜索、读 manifest、统计、校验 |
| P3 | MCP 提交修改草稿和预检，Kagura 负责确认、执行、日志与撤回 |
| P3 | [Inbox 新资产导入](../import-design.md) + [agent 归类](../classification-rules.md) + 人工复核队列 |
| P3 | 元数据补全：作者、作曲者、授权（读 readme / PMX 注释，由 agent 经 MCP 提交） |
| P3 | 缩略图自动生成（用预览层离屏渲染） |
| P3 | UE5 支持：FBX / glTF 预览，导出路径给 UE Python 导入 |

---

## 6. 里程碑

| 阶段 | 内容 | 状态 |
|---|---|---|
| **M0 迁移准备** | 备份 / 文件清单、长路径、建目录骨架、移动工具与压缩包 | ✅ 完成 |
| **M1 迁移计划表** | 扫描、规则 + LLM 归类、计划表；检查贴图跨目录引用、路径长度 | ✅ 完成 |
| **M2 实际迁移** | 按 场景 → 模型 → 动作 整批迁移；全程记日志可撤回 | ✅ 完成（2026-11-23） |
| **M2.5 迁移复核与修正** | 记录改名为 `_asset.manifest.json`、key 与文件夹对齐、作者别名表、保留目录、删除 Effects、15 组同名歌合并 / 拆分 | ✅ 完成（2026-11-24） |
| **M3 Kagura MVP** | 扫描、索引、浏览、筛选、详情、编辑与撤回 | ✅ 完成（2026-11-24） |
| **M4 解析与去重** | P1：头部解析、去重、歌曲视图、模型预览 | 4.1～4.3 ✅，4.4～4.5 待做 |
| **M5 预览与工程** | P2：动作预览、兼容提示、Projects、Blender 交接、只读 MCP | 2～4 周 |
| **M6 扩展** | P3：MCP 写操作、Inbox + agent 归类、元数据补全、自动缩略图、UE5 | 按需 |


### M3 进度（仓库 [SNamiris/Kagura](https://github.com/SNamiris/Kagura)）

| 步骤 | 内容 | 状态 | commit |
|---|---|---|---|
| 0 | Cargo workspace、kagura-core、Tauri 2 骨架、内嵌 schema；rustfmt / clippy 配置 | ✅ | `3126a27` `5783ed8` `41bff92` |
| 1 | `tools/export_golden.py` 导出标准答案（safe 7,105 条、destination 8,824 条、scan_summary） | ✅ | `ce0254b` |
| 2 | `naming`：复刻 `safe` / `rel`，22 个边界用例 | ✅ | `d29c94f` |
| 3 | `manifest`：识别 Asset / ForeignManifest / RuntimeConfig / SourceJson；保留换行与 BOM 的写回 | ✅ | `b75f3f8` `4f83d7a` |
| 4 | `layout` + `scan`：按 key 算目录、只在预期深度找记录、跳过保留目录与重解析点、歌曲索引 | ✅ | `25cff65` |
| 5 | `check`：报告共 9 项，包括 8 项一致性检查（含 `newline_style`）和 1 项扫描错误统计（`scan`）；`check_library` 命令约 1.8 秒 | ✅ | `068bf88` `5a0a4e4` |
| 6 | `index`：SQLite + FTS5 trigram、增量更新、筛选与统计、按需 BLAKE3 | ✅ | `a39ae75` |
| 7 | [Tauri 界面](../ui.md)：真实库扫描、虚拟网格与列表、筛选、详情与引用跳转、打开目录、库检查 | ✅ | `3fd73f3` |
| 8 | 在界面编辑标签、评分、简评和来源链接，校验冲突、同步索引、按日志撤回 | ✅ | `a0030d1` `78678c9` |

M3 收尾时 workspace 共 52 项测试全部通过，覆盖 Tauri 命令、编辑与撤回、并发与中断恢复，以及真实库索引、manifest 往返和目录对照（设 `KAGURA_LIBRARY=G:\MMD` 并加 `--include-ignored`）。

日常检查使用 [开发环境](../../README.md#日常验证)准备的副本，运行 `cargo run --locked -p kagura-core --example check_library -- .\.local\tests\mini_library`。真实库复核见[交接记录](../handoff-20261222.md#复核真实库基线)。

**和 Python 版的已知差异**（均不影响现有库）：浮点 `1e-05` 写成 `0.00001`；大小写折叠用完整 Unicode casefold，与 Python 3.10 有 116 个码点不同，库内名字均未用到；扫描更严格（错误层级标为 `UnexpectedDepth`，缺 `format` 视为外来文件）。

### M4 进度

| 步骤 | 内容 | 状态 | commit |
|---|---|---|---|
| 4.1 | 流式读取 PMX / PMD / VMD，按文件段报告解析错误，抽样与 Python 对照 | ✅ | `d951964` |
| 4.2 | 增量缓存解析结果，详情显示模型与动作数据，筛选缺失贴图和非标准骨骼 | ✅ | `f0502ee` |
| 4.3 | 后台并行 BLAKE3、暂停和续算、重复文件与资产集合报告、JSON 导出 | ✅ | `4f1bb42` `8d8baab` |
| 4.4 | 歌曲视图对照动作与镜头的帧数、时长和目标模型，比较动作需要的表情与模型表情。参考 [15 组同名歌案例](../reviews/song-dups-20261124.md) | 下一项 | |
| 4.5 | 使用 babylon-mmd 预览模型、旋转视角并切换变体 | 待做 | |

**M4.4 的起点**　[歌曲详情](../../ui/src/details/Details.tsx)已能按部件分组、列出音频和跳转关联版本。单个文件的解析信息见 [ParsedFiles](../../ui/src/details/ParsedFiles.tsx)。下一步在歌曲详情集中对照这些信息，随该功能提取 `details/SongSection.tsx`。

**编辑保护**　[App.tsx](../../ui/src/App.tsx)仍负责拦截未保存时的离开操作。已有[离线回归](../../ui/tests/scenarios.js)覆盖冲突重载与草稿保留。补齐保存中关窗、重扫和切库的交互用例后，再提取 `editing/useEditGuard.ts`。

#### 阶段验收记录

2026-11-24 完成 4.1～4.2，workspace 共 61 项测试通过。真实库 20,953 个模型与动作文件，首次解析并写入缓存用时 256.100 秒；98 个 VMD 的段结构或签名异常，诊断保存在索引中。详见[解析设计与实测](../core-design.md#310-parse模型与动作)。

2026-11-24 完成 4.3，workspace 68 项测试通过。4 线程从空哈希缓存读完全部 102,431 个负载文件，用时 195.518 秒。默认排除项下有 9,175 个重复组，可回收逻辑字节数为 29,964,763,613。另有 94 组疑似整份重复，涉及 189 份资产，以及 300 对严格子集。[去重口径与实测](../core-design.md#38-hash) · [重复页](../ui.md#重复)

---

2026-12-22 完成代码库目录重构及复查修复。手动搬迁可保留编辑历史，普通切库失败会回滚索引。报告分页与导出共用同一版本，重载冲突清单前会保护草稿。测试结果和变更范围见[归档验收记录](../archive/refactoring.md#复查修复与回归验证)。

## 7. 资产库基线与历史记录

### 2026-12-22 归档后基线

据[收尾验收](../reviews/closeout-20261222-applied.md#验收)，库内共 **8,550 份记录**，包括 1,895 份模型、1,339 份场景、2,202 首歌曲和 3,114 份动作素材。索引收录 95,971 个负载文件、2,702 条引用。九项库检查均为零，整包重复为零，保留 127 对用途独立的严格子集。

当次盘点共 105,235 个文件，含上述负载、8,550 份清单和 714 个其他文件。撤回依赖 `_Duplicates` 的原件和 `_design\migration_runs` 的日志，见[批次与撤回说明](../handoff-20261222.md#资产归档与撤回)。

### 2026-11-24 初始对照数据

**Library：111,968 个文件，179.9 GB，8,824 份记录**

| 类型 | 数量 | 细分 |
|---|---|---|
| 模型 | 2,036 | 角色 1,627 / 物品 409 |
| 场景 | 1,358 | 一般场景 1,180 / 天空球 178 / HDRI 0 |
| 歌 | 2,220 | 有作曲者 14 首 |
| 动作素材 | 3,210 | pack 1,925 / motion 973 / camera 251 / pose 38 / lip 14 / face 9 |

**复核结果**：ID 无重复；所有记录都在 key 对应的路径；资产间引用（song / related / sets / requires / derived_from）无悬空；记录里列出的文件全部存在；歌曲索引可正常建立；没有空目录、没有缺 manifest 的素材目录；作者无大小写重复；最长路径 214 字符。

**待补的元数据**
- 作者不明：模型 1,289（63%）、场景 725（53%）、动作素材 2,898（90%）
- 作曲者不明：2,206 / 2,220 首歌
- 授权有明确信息：模型 433、场景 65，其余未知（做 Mod 前要优先补）
- 作者别名表只有 9 条

**库外目录**
| 目录 | 文件数 | 大小 | 说明 |
|---|---|---|---|
| Tools | 1,910 | 2.9 GB | 工具与教程 |
| _Duplicates | 51,668 | 9.0 GB | 确认重复后移出，项目基本完成后清理 |
| _design | 36,643 | 19.9 GB | 其中 migration_runs 是撤回用的暂存，项目基本完成后清理 |
| Projects | 44 | — | 现有 Mod 工程 |
| Inbox | 8 | — | 旧笔记 txt |
| Archives | 0 | — | 压缩包已解压归档，目录为空 |

### 迁移和归档记录
- 2026-11-22 首次扫描：约 24.4 万文件、290 GB
- 2026-11-24 删除 `Library\Effects`（1,757 份记录，含 547 个 ray-mmd HDRI，约 42.6 GB）；记录清单在 `_design\migration_runs\effects-removal-20261124\`
- 2026-11-24 [15 组同名歌复核与处理结果](../reviews/song-dups-20261124.md)。11 组合并，Satisfaction 按同名异曲区分，bad guy / Gentleman / Say So 按剪辑长度拆分。日志在 `_design\migration_runs\song-dedup-20261124\`
- 2026-11-24 全部 8,824 份 manifest 由 CRLF 统一转为 LF（只改换行，内容不变）；备份、日志与 `undo.py` 在 `_design\migration_runs\manifest-lf-20261124\`。`Library\.editorconfig` 规定记录文件用 LF
- 2026-11-26 执行 78 组已审定的整份重复合并，归档 79 份资产（2,763,909,271 负载字节）。库内剩 8,745 份记录，检查 0 个问题，16 组重复留待人工确认。[执行与撤回记录](../reviews/dup-assets-20261126-applied.md)
- 2026-12-12 按人工决定完成余下 16 组合并，归档 16 份重复资产及 7 份父歌记录，库内剩 8,722 份记录。九项检查均为 0，整份重复降至 0 组。[执行与撤回记录](../reviews/dup-assets-20261212-applied.md)
- 2026-12-20 完成 30 对严格子集归档，移出 1,123 个负载文件（1,522,257,343 字节），库内剩 8,692 份记录。九项检查均为 0，严格子集由 293 对降至 263 对。[执行与撤回记录](../reviews/subset-20261220-applied.md)
- 2026-12-22 分两批归档 109 个子包及 6 份旧歌曲记录。库内 8,577 份记录、96,545 个索引负载文件、2,707 条引用。整份重复 0 组，严格子集 150 对，其中 127 对保留独立用途，另 23 对待复核。九项检查均为 0。[决定、验收与撤回](../reviews/subset-20261222-applied.md)
- 2026-12-22 余下 23 对处理完毕，另归档 22 个包和 5 个旧父歌。当前 8,550 份记录，95,971 个索引负载、2,702 条引用，九项检查均为 0。整份重复 0 组，保留的 127 对与原 B 类逐项一致。[复核和恢复](../reviews/closeout-20261222-applied.md) · [旧名与路径](../reviews/closeout-20261222-paths.json)

---

## 8. 决定记录

**已决定（2026-11-24）**
- [x] **数据分工原则（2026-11-24）**。manifest 只保存无法从文件推导的信息，包括作者、授权、来源、标签、评分、简评、key 和变体划分。PMX/VMD 解析结果、BLAKE3 和文件清单只存在索引中。索引是可重建的缓存，以资产文件为准，扫描时依据文件大小和修改时间（size + mtime）自动更新，BLAKE3 失效后在下次哈希任务中重算。schema 保留 `tech` 以兼容现有记录；日常写入不更新它，读取时也不把它作为可信来源。导出或 MCP 读取需要携带技术信息时按需生成；需要随文件夹保存时，明确标注快照日期。把技术信息写回后，PMX 变化会使它过期，单看 manifest 无法察觉。每份 manifest 也只有一个 `tech`，而同一模型的多个变体可以有不同的解析结果。
- [x] 标准骨骼只用于角色模型（`model.kind=character`）的详情与筛选，道具保留骨骼名称和数量。
- [x] 前端采用 React + TypeScript + Vite；资产浏览的虚拟列表和网格使用 TanStack Virtual。
- [x] 记录文件换行：库内统一 LF；新建文件用 LF、无 BOM；写回已有文件时保留原换行和 BOM（兜底）；check 报告不是 LF 的文件，可用 `normalize_newlines` 恢复
- [x] MCP 草稿：JSON Patch 和整份 manifest 都接受；低风险草稿（只改标签、来源链接、别名、简评）允许自动执行，其余需确认
- [x] 作者不明：文件夹名保持 `_Unknown`，界面上显示为「未知」
- [x] 桌面框架：**Tauri**（Rust 后端 + Web 前端）。读取、校验、命名规则用 Rust 重写，`_design\migration\plan.py` 作为参考实现与对照测试
- [x] 暂存清理：`_Duplicates`、`migration_runs`（约 29 GB）**暂不清理**，等项目基本做完再处理
- [x] 乱码文件名：等 Kagura 实际扫描时再评估（PMX 按文件名找贴图，改名需同步改 PMX 内路径）
- [x] 不内置 LLM：改为提供 **MCP 服务**，由外部 agents 协作整理（归类、补元数据、复核）

**以后再定**
- [ ] 子模块命名：等真开始做 UE5 支持再说
- [x] [MCP 工具与权限](../mcp-design.md)分为只读和提交草稿两级。执行与撤回由 Kagura 控制。

## 9. 相关文件

- [仓库结构](../repository-structure.md)列出当前模块与职责。[已归档的重构计划](../archive/refactoring.md)保留原计划、实施顺序与复查结果。
- [核心库设计](../core-design.md) · [MCP 设计](../mcp-design.md) · [资产 schema](../../schemas/)
- [资产归类与元数据复核](../classification-rules.md)供 M5 的 `kagura://rules` 和 M6 草稿使用。[Inbox 导入设计](../import-design.md)记录计划中的拆包、预检、验收与撤回流程。
- [15 组同名歌复核](../reviews/song-dups-20261124.md)记录歌曲版本判断的依据和实际处理结果。

历史资料仍保存在资产库根下的 `_design/`。其中 `prompts/` 是原始提示词，`migration/plan.py` 是命名与路径规则的 Python 对照实现，`review_20261123.md` 是早期复核快照，`trial_library/` 的 29 份试填草稿格式已过时。撤回依赖 `migration_runs/` 和库根的 `_Duplicates/`，见[交接记录](../handoff-20261222.md)。
