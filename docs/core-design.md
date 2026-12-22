# Kagura 核心模块设计（Rust）

> 2026-12-22 更新 · 对应[开发计划](plan/PLAN.md#6-里程碑)的 M3 和 M4.1～4.3。
> 迁移工具 `plan.py`、`scan.py`、`transaction.py` 是早期行为的对照实现。

---

## 1. 原则

- **核心库与界面分开**：`kagura-core` 不依赖 Tauri。Tauri 应用和以后的 MCP 服务都调用同一个核心库，规则只写一份。
- **行为与 Python 版一致**：命名、路径、识别规则以 `plan.py` 为准。用 Python 版从真实库导出「标准答案」，Rust 版逐条对照（见第 5 节）。
- **区分浏览和写入**。扫描、解析和哈希只读取资产文件。桌面编辑器通过 `txn` 校验并保存单份清单。按复核决定批量移动资产由独立的归档工具处理。
- **文件为准**。SQLite 索引可以重建，哈希和解析结果需要重新计算。编辑日志与归档原件须单独保留，重建索引无法恢复这些撤回材料。

---

## 2. 仓库结构

[仓库目录结构](repository-structure.md)列出实际目录、各功能的代码入口、测试与本地文件位置。核心库实现位于 [src/](../crates/kagura-core/src/)，开发示例和批次工具位于 [examples/](../crates/kagura-core/examples/)，集成测试位于 [tests/](../crates/kagura-core/tests/)。

[前端调用](../ui/src/api.ts)对照[桌面命令注册表](../src-tauri/src/lib.rs)。命令层负责调度和状态锁，业务规则由[核心库](../crates/kagura-core/src/lib.rs)实现。M5 规划中的 [MCP 服务](mcp-design.md)将复用核心库。

[现行开发计划](plan/PLAN.md)列出后续工作。[重构计划](archive/refactoring.md)已归档，其中的预期目录包含后续拟提取的组件。资产库的 `Library/` 结构另见[资产库目录规范](plan/PLAN.md#2-目录结构资产库规范已按此迁移完成)。

---

## 3. kagura-core 模块

| 模块 | 职责 | Python 对应 |
|---|---|---|
| `consts` | `MANIFEST`、`MANIFEST_ALT`、`FORMAT`、`SONG_RESERVED`、长度上限 | plan.py 顶部常量 |
| `naming` | `safe()`、`utf16_len()`、相对路径检查、Windows 保留名 | `safe` `length` `rel` `DISALLOWED` `RESERVED` |
| `layout` | 根据 key 生成目录，判断保留目录和各层级允许的资产类型 | `destination` `song_path` `is_song_reserved` |
| `manifest` | 读写清单、识别元数据角色、遍历资产引用 | `load` `dumps` `metadata_role` |
| `schema` | 嵌入 schema，校验 manifest | `validators` `validate` |
| `scan` | 遍历 Library，产出记录、跳过项和错误 | `iter_library_metadata` `known_songs` `scan.reparse` |
| `check` | 全库一致性检查（路径、引用、文件存在、ID 重复） | 这几轮复核用的脚本 |
| `index` | SQLite 索引、FTS5 搜索、详情、路径核验和库根重定向 | `migrate.py index`（简化版） |
| `index::hash`、`index::dedup` | 分批计算 BLAKE3，按文件或资产集合生成重复报告 | 迁移脚本使用 SHA-256 |
| `parse`、`index::formats` | 读取 PMX、PMD、VMD，缓存解析结果和错误 | [解析对照脚本](../tools/verify_parse.py) |
| `txn` | 单份清单编辑、冲突检测、日志恢复、撤回与编辑历史归属 | `transaction.py` 的部分职责 |

### 3.1 `naming`

```rust
pub fn utf16_len(s: &str) -> usize;
pub fn safe(name: &str, limit: usize) -> Result<String, NamingError>;
pub fn check_rel(path: &str) -> Result<(), NamingError>;   // 对应 rel()
pub fn is_reserved_device(segment: &str) -> bool;           // CON / PRN / COM1 …
```

`safe()` 必须**逐步复刻** Python 的行为，包括它的小毛病，否则文件夹名会对不上：

1. 把 `< > : " / \ | ? *` 和 `\x00-\x1f` 换成 `_`
2. 两端去掉空格和点（`strip(' .')`）
3. 按 **UTF-16 长度**截断：每次去掉最后一个字符（码点），直到长度 ≤ limit。日文的扩展汉字、emoji 一个字符占 2 个单位
4. 再去掉末尾的空格和点
5. 如果第一个 `.` 之前的部分（去掉末尾空格）是 Windows 保留名：在前面加 `_`，然后取 `name[:limit-1]`。注意这里是**按码点**截断，不是按 UTF-16，这是原实现的行为，照抄
6. 结果为空就报错

长度上限：名称 40，歌曲版本 `edition` 24，动作后缀 `suffix` 24。

`check_rel()`：每一段不能是空、`.`、`..`，不能含非法字符，不能以空格或点结尾，不能是保留名，不能超过 255 个 UTF-16 单位。

### 3.2 `layout`

```rust
pub fn song_dir(key: &Value) -> Result<String, LayoutError>;
pub fn destination(value: &Value, songs: &SongMap) -> Result<String, LayoutError>;
pub fn is_song_reserved(dir: &str) -> bool;
pub fn expected_type(dir: &str) -> Option<&'static str>;
```

| 类型 | 目录 |
|---|---|
| model | `Library/Models/{Characters\|Props}/{safe(author)}/{safe(name)}` |
| stage | `Library/Stages/{safe(author)}/{safe(name)}`（天空球、HDRI 也一样） |
| song | `Library/Motions/{safe(title)}[({safe(edition,24)})]_{safe(composer)}` |
| motion_part | `{歌目录或 Library/Motions/_General}/{part}_{safe(author)}[_{safe(suffix,24)}]` |

- `part` 直接拼接，不经过 `safe()`（取值是固定的枚举）。
- 保留目录只在 `Library/Motions/<歌>/<名字>` 这一层生效，名字比较不区分大小写。
- [layout::expected_type](../crates/kagura-core/src/layout.rs) 按相对目录识别资产层级。完整路径长度由 [check](#36-check) 核对，库根和文件归属由 [index/paths.rs](../crates/kagura-core/src/index/paths.rs) 核验。
- 路径比较：Windows 不区分大小写。程序内部统一用 `/` 分隔的相对路径，只在调用系统接口时转换。

### 3.3 `manifest`

manifest 保存人工维护的信息，可由文件推导的数据进入索引；兼容字段 `tech` 的读取、导出和快照规则见 [PLAN 第 8 节的数据分工原则](plan/PLAN.md#8-决定记录)。

- **读取**时记录 UTF-8 BOM 和换行风格。没有换行按 LF 处理。LF 与 CRLF 混用时记录各自数量，并在扫描报告中列出文件路径。
- **写入**时保留字段顺序，使用两个空格缩进，保留非 ASCII 字符并以换行结尾。库内 manifest 统一为 LF，新文件默认使用 LF 且不带 BOM。写回已有文件时沿用原换行和 BOM，避免只改一个字段却让整份文件显示为改动。混用时选原文件中占多数的换行，数量相同则用新文件默认值，并在写出结果中标记换行已规范化。
- Library 根目录的 `.editorconfig` 指定编辑器将 `_asset.manifest.json` 和 `_index/*.json` 保存为 LF。手动改出 CRLF 或混合换行时，`check_library` 会在 `newline_style` 项下列出资产 manifest，可用 `normalize_newlines` 恢复 LF。
- **存储方式**。完整记录保留为 `serde_json::Value`。校验后可用 `AssetView` 读取 `id`、`ty` 和 `key`。单份编辑仅改写目标字段，见[编辑与撤回](#39-txnm3-单份-manifest-编辑)。
- **资产引用**。[manifest::references](../crates/kagura-core/src/manifest.rs) 返回字段路径和目标 ID，保留数组下标和同一目标的多处引用。库检查、索引写入与[归档计划](../crates/kagura-core/examples/apply_dup_merge/plan.rs)共用这套遍历规则。
- **识别规则**（按顺序）：
  1. 文件名是 `_asset.manifest.json`
  2. 像资产记录：有 `schema` 或 `classified_by`，或 `id` 形如 ULID，或 `type` 是已知类型且带 `id` / `key`，或同时有 `key` 和 `variants`
  3. 像资产但 `format` 不是 `kagura-asset-manifest` → 标为 `ForeignManifest`，跳过并报告，不覆盖
  4. 对其余 JSON，`name` 以 `char:` 或 `stage:` 开头且分别带有 `character` 或 `stage` 对象时归为 `RuntimeConfig`，其余归为 `SourceJson`。两种都跳过。
  5. 像资产且 format 正确 → 交给 schema 校验，**校验失败要报错，不能静默跳过**
- **和 Python 版的一处差别**：Python 的 `validate()` 会顺手往记录里补 `format` 字段（修改了数据）。Rust 版的校验不修改任何数据，补字段只在生成新记录时做。

### 3.4 `schema`

- 用 `include_str!` 把 8 个 schema 编译进程序，构建一个 `$id` → schema 的注册表，校验时能解析跨文件的 `$ref`（`common.schema.json#/$defs/...`）。
- 按 `type` 选择 schema：`model` / `stage` / `song` / `motion_part`。`project`、`game`、`aliases` 也一起注册。
- 错误信息包含 JSON 路径和说明。扫描时每份清单最多收集 8 条。
- [schema.rs](../crates/kagura-core/src/schema.rs) 使用离线注册表解析跨文件引用，已启用 `date`、`uri` 等 `format` 校验。

### 3.5 `scan`

```rust
pub fn scan_library(root: &Path) -> ScanReport;
pub fn scan_library_for_check(root: &Path) -> ScanReport;
pub fn song_map(records: &[Record]) -> Result<SongMap, LayoutError>;
```

- [ScanReport](../crates/kagura-core/src/scan.rs) 将校验通过的清单放入 `records`，将层级错误或外来文件等记入 `skipped`，将重解析点和保留目录入口记入 `pruned`。读取与校验错误见 `errors`，混合换行路径另列在 `mixed_newlines`。
- 两种扫描都跳过重解析点。`scan_library` 跳过歌曲保留目录的整棵子树，`scan_library_for_check` 还会盘点其中的目录和文件，供库检查及索引重建使用。两者都不会将保留目录中的清单当作资产。
- 只有[约定的位置](#32-layout)可以放资产清单。模型有 `Characters` 或 `Props` 分类层，场景直接按作者和名称分层。歌曲目录下可有素材，`_General` 下只识别素材。其他层级的同名文件标为 `UnexpectedDepth`。
- `song_map`：歌曲 ID 不能重复，歌目录必须和 `song_dir(key)` 完全一致，否则报错。

### 3.6 `check`

[check_library](../crates/kagura-core/src/check.rs) 返回八项一致性检查和一项扫描错误统计。报告还列出每个问题的相对路径与说明。

| 检查 | 说明 |
|---|---|
| `id_unique` | ULID 不重复 |
| `path_matches_key` | 记录所在目录等于 `destination()` 的结果 |
| `refs_resolve` | `song`、`related`、`sets`、`requires`、`derived_from`、`tested_with` 都能找到对应的资产 |
| `files_exist` | `variants`、`parts`、`files`、`audio` 里列出的文件都存在 |
| `no_orphan_dirs` | 资产目录和素材目录都有 manifest；没有空目录 |
| `author_case` | 同一分类下没有只差大小写的作者目录 |
| `path_length` | 文件和目录的完整路径不超过 240 个 UTF-16 单元 |
| `newline_style` | 列出使用 CRLF 或混合换行的资产清单 |
| `scan` | 汇总扫描、读取、解析与 schema 校验错误 |

### 3.7 `index`

`Index::default_path()` 返回 `%APPDATA%\Kagura\index.sqlite`。`Index::open(path)` 接受自定义缓存路径。已知库根时，使用 `Index::open_for_library(path, root)` 在创建数据库和目录前解析真实路径并拒绝库根内的输出。SQLite 采用 WAL。缓存的 `application_id` 为 `0x4B475241`，`user_version` 为 2。常规打开可重建旧版缓存，`open_existing_for_library` 只接受可复用的现有索引。表定义见 [schema.sql](../crates/kagura-core/src/index/schema.sql)。

| 表 | 内容 |
|---|---|
| `assets` | `id` 主键，`rel_dir` 唯一且相对 MMD 根。列有 `type, kind, author, name, name_original, title, composer, edition, part, suffix, song_id, character, series, rating, added, updated, license_explicit, manifest_mtime, manifest_size, manifest_json`。可选字段缺省为 NULL，完整 JSON 保留键顺序。 |
| `refs` | `from_id, to_id, field`。按 `manifest::references` 返回的路径保存引用，例如 `sets[0].motion[0]`。 |
| `tags` | 主键为 `(id, tag)`，并按标签建索引。 |
| `files` | 主键为 `(asset_id, rel)`，相对资产目录记录文件的字节数 `size`、Unix 纳秒 `mtime`、可空的十六进制 `blake3`。资产自己的 manifest 由 assets 表记录。歌曲拥有直属文件及保留目录中的文件，素材拥有各自的子树。 |
| `assets_fts` | FTS5 `trigram`，以 rowid 对应 assets。搜索 name、name_original、author、character、series、title、title_alias、tags、note。显示名、key 中的名称和作者别名均可检索，数组用换行连接。 |
| `meta` | 单行记录规范化的库根、上次成功扫描的 Unix 秒数、资产数及归属到资产的负载文件数。 |
| `skipped_manifests` | 以路径为主键，缓存预期深度的外来 manifest、运行配置与普通 JSON 的 mtime 和 size。内容发生变化后重新识别。 |
| `model_info`、`motion_info` | 每个资产内相对文件名各有一行。模型保存双语名及注释、格式、编码、网格与骨骼等计数和标记。动作保存目标、最大帧号、秒数及六类关键帧数。失败行保存段名、偏移和原因，未知读数为 NULL。 |
| `model_bones`、`model_morphs`、`motion_bones`、`motion_morphs` | 每行通过 `info_id` 关联解析结果。模型按文件顺序保存名称，动作保存去重的轨道名。 |
| `model_textures`、`model_variants` | 保存贴图原名、库内解析路径和存在状态；变体表关联 manifest 声明的模型文件，用于筛选。 |
| `parse_state` | 记录文件清单与贴图复核的版本，以及重定向时核对的相对路径摘要。移除文件时级联清理结果，大小或修改时间变化时清除该文件的旧解析。 |

`rebuild(&report)` 在一个事务内重建缓存。推荐传入 `scan_library_for_check(root)` 的完整清单。`update(root)` 遍历目录项，以大小和纳秒修改时间判断哪些 manifest 需要重新读取、校验。资产的增删改和文件清单在同一事务内同步，未变文件保留哈希，失败时回滚。切换到另一个库根会重新填充缓存。

桌面端打开库时，`Index::update_and_recover` 先取得编辑日志锁，再在同一个 SQLite 写事务中更新索引并恢复编辑记录。失败时回滚扫描和设置，原库的哈希与解析缓存仍可用。切库或重定向时若哈希任务尚未停止或解析仍在运行，桌面端会在取得数据库写锁前提示稍后重试。

手动搬迁后使用[重定向库根](ui.md#重定向库根)。`Index::reconnect_library` 在编辑锁和 SQLite 事务内核对目标的资产清单、`Library` 内相对文件路径摘要、已索引负载文件的大小与修改时间。原库根可以已移走、留空或保留副本。核对通过后，索引仅按原规范路径更新 `meta.root`，保留扫描时间、FTS、哈希与解析缓存。提交失败时回退编辑历史映射和设置。

切换路径时，桌面端在提交前将操作、原路径和目标路径写入 `settings.json` 的临时字段 `pending`。若进程中断，启动时以索引中的原库根和保存的目标路径核对该字段。只有匹配的 `reconnect` 才能在复核文件后迁移编辑历史，`switch` 只重新建立目标库索引。路径不一致且缺少有效记录时保留原索引，等待用户手动选择。索引已指向目标时按正常启动检查，成功后清理标记。

`search(query, filters, limit, offset)` 返回总数、当前页及 `used_like`。三个及以上 Unicode 码点走 FTS5 字面子串搜索，一个或两个改走转义过通配符的 LIKE，空串用于浏览。LIKE 自带的大小写折叠限于 ASCII。可按类型、kind、key.author、标签、元数据缺失筛选，按名称、添加日期、更新日期或评分排序，以 ID 稳定分页。`get(id)` 返回完整 manifest，`children(song_id)` 返回歌曲的动作素材。`stats()` 按类型统计资产。作者和作曲者不明取 key 中的 `_Unknown`。授权明确表示 commercial、modify、redistribute 至少一项为布尔值，明确禁止也计入。

运行以下示例可在库外重建缓存，并查看耗时、数量和大小。

```powershell
.\tools\local.ps1
cargo run -p kagura-core --release --example build_index -- .\.local\tests\mini_library
```

`build_index`、`parse_library`、`hash_library` 和 `hash_bench` 默认共用仓库的 `.local/index/index.sqlite`。可在各自参数末尾指定其他开发索引，`hash_bench` 的索引参数位于每轮读取量之前。真实库的扫描、清单、校验与索引测试集中在 `tests/index_real/`，默认全部忽略。索引测试使用 `.local/tmp/` 中的临时数据库。按[交接记录](handoff-20261222.md)确认真实库根并设置 `KAGURA_LIBRARY` 后，单独验证索引可运行 `cargo test --locked -p kagura-core --release --test index_real -- --ignored --exact real_index --nocapture`。

### 3.8 `hash`

[index/hash.rs](../crates/kagura-core/src/index/hash.rs) 和 [hash/parallel.rs](../crates/kagura-core/src/index/hash/parallel.rs) 为 `Index` 实现 `hash_asset`、`hash_all` 和 `hash_all_parallel`。[index/dedup/](../crates/kagura-core/src/index/dedup/) 负责分组与导出，[桌面报告缓存](../src-tauri/src/desktop/reports.rs)负责在多次请求间复用结果。

负载文件来自索引的 `files` 表，摘要保存在该表的 `blake3` 列。并行版本按文件分配 1～4 个读取线程，默认 4 个。各自使用 256 KiB 缓冲区。大小与纳秒 mtime 相同的已哈希文件直接复用。新文件经扫描进入清单。写缓存前复核库根、资产归属、路径和文件状态。

桌面通过独立 SQLite 连接执行后台任务。进度包含总量、已完成字节和文件数、复用量、读取速度和预计剩余秒数。暂停或取消可在大文件中途生效，已读完文件的摘要分批提交并保留，尚未读完的文件下次从头读取。可用 `cargo run -p kagura-core --release --example hash_library -- G:\MMD 4` 运行同一流程。Windows 下的 `hash_bench -- --uncached G:\MMD` 可绕开系统文件缓存比较线程数。

任务失败时，后台线程在同一读事务中核对库根并读取已提交的哈希覆盖量，按任务代次更新进度。重扫后，非运行中的任务从索引重新读取覆盖量，清除旧错误。桌面端只在同一个库连接内比较报告修订号。当前报告窗口用一个 `snapshotId` 共享内存中的报告，翻页和导出期间无需保持 SQLite 读事务。

**文件重复。** `Index::duplicate_report(options)` 在一个一致的 SQLite 快照中按内容分组。每组至少两份；可回收逻辑字节数为单份大小乘以多余份数。涉及两个或更多资产的整组归入跨资产，其余归入资产内。两类分别按可回收字节数降序排列。扩展名统一小写；同一内容有不同后缀时，先按资产目录和相对路径留第一份，其余各自计入实际后缀，避免重复累加。物理文件共享、压缩和资产引用都会影响真正能释放的空间。

默认隐藏负载小于 4,096 字节的文件、大小写无关的 `toon01.bmp` 至 `toon10.bmp`，以及场景中大小至多 64 KiB、文件名含 `controller`、`コントローラ` 或 `控制器` 的 PMX/PMD。三个条件可分别切换。部分哈希也能浏览文件组，报告同时给出覆盖率。

**资产重复。** 仅比较负载非空且所有文件均已哈希的资产。按所有不同内容的哈希集合分组，包含文件筛选中被隐藏的负载；文件名、目录层级和相同内容在单份资产内的重复次数不影响判定。相等集合列为疑似整份重复，严格子集列出有方向的资产对。相等组按单份集合的不同内容总字节数降序排列。候选超集从最少见哈希的倒排表中取得，再验证集合包含关系。桌面分页浏览结果，JSON 导出完整快照。

#### 真实库去重验收（2026-11-24）

G 盘为 NVMe SSD。从空哈希缓存读取 102,431 个负载文件，共 179,539,870,038 字节。4 线程全库哈希并写入缓存用时 195.518 秒，平均 876.06 MiB/s，另计增量扫描 0.902 秒。Windows 无缓存测试使用九组不重叠的分层样本，每组 496 个文件，三轮轮换线程数，每档合计读取约 2.24 GiB。1、2、4 线程分别为 247.97、483.92、858.61 MiB/s。

| 文件范围 | 重复组 | 参与路径 | 可回收逻辑字节 |
|---|---:|---:|---:|
| 默认 · 跨资产 | 8,270 | 32,234 | 27,845,345,169 |
| 默认 · 资产内 | 905 | 2,365 | 2,119,418,444 |
| 默认 · 合计 | 9,175 | 34,599 | 29,964,763,613 |
| 显示全部 · 跨资产 | 9,747 | 40,777 | 27,856,333,052 |
| 显示全部 · 资产内 | 1,041 | 2,702 | 2,119,686,531 |
| 显示全部 · 合计 | 10,788 | 43,479 | 29,976,019,583 |

无变化时复核哈希用时 4.949 秒，102,431 个文件全部命中缓存，另计清单更新 0.567 秒。从现有缓存生成默认报告用时约 0.13 秒。8,824 份资产中有 6,935 份拥有非空负载，均完成哈希。发现 94 组疑似整份重复，涉及 189 份资产，另有 300 对严格子集。Rust 与独立 Python 查询对两种筛选口径、扩展名前十和整份重复前十的结果一致。

按默认筛选统计，可回收逻辑字节最多的十种扩展名如下。

| 扩展名 | 涉及组数 | 文件数 | 可回收字节 |
|---|---:|---:|---:|
| tga | 794 | 3,647 | 7,895,070,193 |
| wav | 213 | 432 | 7,127,258,284 |
| png | 3,512 | 11,679 | 4,324,699,356 |
| bmp | 1,594 | 8,014 | 3,221,081,938 |
| vmd | 1,140 | 2,316 | 2,029,286,638 |
| avi | 1 | 2 | 1,918,765,400 |
| pmx | 341 | 765 | 1,034,851,685 |
| spa | 313 | 1,997 | 560,163,432 |
| dds | 125 | 563 | 465,884,652 |
| x | 139 | 305 | 350,654,097 |

疑似整份重复的前十组按单份去重后字节数排列。表中同一首歌的两个包均为独立的素材资产。

| 资产目录或归属差异 | 资产数 | 不同内容数 | 单份字节数 |
|---|---:|---:|---:|
| Dream of You 下的普通 pack 与带 CHUNG HA 后缀的 pack | 2 | 18 | 126,678,940 |
| Tda Haku Crazy，分别归于 InoriAruma On DeviantArt 和 _Unknown | 2 | 51 | 74,645,630 |
| Tda Haku Long Pajama Shirt，原名、(Tda Haku a)、(Tda inori) | 3 | 33 | 64,864,162 |
| nac_platinaDR 与『プラチナ』-shin'in future Mix- DANCEROIDver 的 pack | 2 | 5 | 59,526,412 |
| モンテコア名下的 CHIRNO_MMD 与 Montecore Cirno | 2 | 19 | 56,992,661 |
| Midas Touch 下的普通 pack 与带 KISS OF LIFE 后缀的 pack | 2 | 12 | 55,716,525 |
| 场景「京都花火祭」与「红龙舟（有内室）」 | 2 | 30 | 55,437,566 |
| Savage 下的普通 pack 与带 aespa 后缀的 pack | 2 | 7 | 50,970,375 |
| Bon Bon Chocolat 下的普通 pack 与带 EVERGLOW 后缀的 pack | 2 | 5 | 48,365,860 |
| Next Level 下的普通 pack 与带 aespa 后缀的 pack | 2 | 11 | 46,933,650 |

### 3.9 `txn`（M3 单份 manifest 编辑）

打开详情时，`Index` 从同一份磁盘字节解析 manifest 并计算 BLAKE3。桌面编辑器将该哈希与补丁交给 `Index::edit_manifest(root, id, patch, base_hash)`。可编辑字段为 `tags`、`rating`（0～5，0 表示未评）、`note` 和 `source.url`。补丁必须符合白名单，省略表示保持原值，`source.url = null` 表示移除链接。评分只由用户在桌面编辑器设置。保存实质修改时按上海当天日期填写 `updated`。

核心库通过索引中的 ID 定位库内普通文件，核对原始字节哈希、资产角色、schema 和 key 对应的实际目录。它在原始 UTF-8 文本中替换修改字段的值或插入新成员，保留其他成员的字节、顺序、BOM 和现有换行。生成的内容再次通过 schema 与目录校验后，在同目录写入临时文件并刷盘，重新核对路径和哈希，再原子替换。索引用 SQLite 事务单独刷新该条资产，标签及全文搜索随即生效。

编辑日志位于 `%APPDATA%\Kagura\edits\YYYY-MM.jsonl`。每条记录含编辑编号、库根、资产 ID、相对路径、上海时间、旧/新 BLAKE3、改动字段和旧文件的完整 UTF-8 文本（含原始 BOM 和行尾，按 JSON 字符串转义）。Kagura 各实例共用操作系统文件锁。替换前先持久化待完成记录，更新索引后原子发布月度日志。中断后打开库会按磁盘哈希补全索引和日志；如果出现第三种内容或资产已移走，保留恢复记录并报告冲突。

`list_edits` 按当前库返回最近修改和撤回状态。`undo_edit` 要求当前字节仍匹配该次编辑的新哈希，才从日志恢复原字节，并用独立记录关联原编辑。其他程序在打开详情后所做的更改会触发冲突。在 Windows 上，目标文件的读句柄须在原子替换前关闭，未参与 Kagura 文件锁的外部写入者仍可能在最后一次哈希核对与替换之间抢先写入。

重定向库根时保留月度日志原文。`edits/.relocations.json` 按原根和编辑编号记录当前归属，查看和撤回时使用该映射，因此旧路径可由其他库复用。任一端存在未恢复的编辑或目标已有关联的其他库历史时拒绝重定向。

#### 已复核批次的归档与撤回

[apply_dup_merge](../crates/kagura-core/examples/apply_dup_merge/main.rs) 是独立的批次工具。[计划模块](../crates/kagura-core/examples/apply_dup_merge/plan.rs)生成目录与清单操作。[日志模块](../crates/kagura-core/examples/apply_dup_merge/journal.rs)用内存视图模拟文件变化，执行前记录 `Intent`，完成整组后记录 `Commit`，倒序撤回时逐步记录 `Reverted`。

[收尾批次](../crates/kagura-core/examples/apply_dup_merge/plan/closeout.rs)重试时先按日志还原预期状态，对照确认计划检查清单、引用和负载。最后一步已经落盘但还没记账时可继续。移回目录前再次核查文件。预演与撤回入口见[交接记录](handoff-20261222.md#资产归档与撤回)。

后续的 [MCP 草稿](mcp-design.md#5-执行流程)与 [Inbox 导入](import-design.md#4-预检与执行)仍在规划中。通用批量移动流程计划在预检时排除目标冲突、悬空引用和非法路径，执行前再次核对卷序列号与文件 ID，按步骤记录可撤回的操作。

### 3.10 `parse`（模型与动作）

解析器使用 128 KiB 的 `BufReader<File>`，按段读取计数、名称和帧号，按索引宽度跳过几何、插值及物理参数。跳过前检查是否超出文件长度。错误包含段名、从文件开头计的字节偏移和原因。PMX 单段解码文本上限为 8 MiB，文本和名称列表的读入预算为 64 MiB。无效编码用替换字符解码。

- **PMX 2.0 / 2.1** 识别 UTF-16LE / UTF-8、双语模型名和注释、顶点、三角面、贴图、材质、骨骼、表情、刚体与关节。保留骨骼名和表情名。
- **PMD** 以 Shift-JIS 读取模型名、注释与定长名称，支持英文扩展。从材质的纹理文件名字段拆出 `*` 分隔的贴图及球面贴图，按首次出现去重。表情计数排除 base。
- **VMD** 识别 `0002` 的 20 字节目标名和 `file` 的 10 字节目标名。统计骨骼、表情、镜头、光照、自阴影和 IK 显示六段，记录各段共同的最大帧号、使用的骨骼及表情名。时长按最大帧号 / 30 计算。目标为「カメラ・照明」或包含镜头关键帧时标记为镜头。

`STANDARD_BONES` 默认检查「センター、上半身、下半身、首、頭、左腕、右腕、左足、右足」九个名称。调用者可用 `has_required_bones` 指定另一份清单。刚体数大于零表示有物理。贴图相对模型文件定位，允许库内共享贴图，越出 Library 的路径与重解析点记为缺失。模型筛选按资产去重，只统计 manifest 声明的变体。标准骨骼只用于角色模型，其他资产的详情返回空标记。

每次打开库或重扫后，桌面用独立 SQLite 连接在后台运行解析，按批提交。读写解析缓存期间仍可浏览已有资产。成功结果和损坏文件诊断均以大小和纳秒修改时间复用；贴图增删可以单独更新存在状态。解析全程只读资产文件，技术数据存入索引。可用 `cargo run -p kagura-core --release --example parse_library -- G:\MMD` 复核计数与耗时；再运行 `python -B tools/verify_parse.py G:\MMD <索引路径>` 按稳定路径抽样，各对照 200 个 PMX 和 VMD。

#### 真实库验收（2026-11-24）

Windows release 版本在空解析缓存上读取 20,953 个文件并写入结果，用时 256.100 秒。另计基础索引重建 25.785 秒。无变化的复跑中，清单更新 0.501 秒，解析缓存复核 0.062 秒，重读 0 个文件。

| 格式 | 文件数 | 成功 | 失败 |
|---|---:|---:|---:|
| PMX | 6,125 | 6,125 | 0 |
| PMD | 1,022 | 1,022 | 0 |
| VMD | 13,806 | 13,708 | 98 |

| VMD 出错段 | 数量 | 实际文件及诊断示例 |
|---|---:|---|
| 光照 | 67 | `爆発モーション.vmd`，偏移 181，声明需要 3,640 字节，余 61。 |
| 自阴影 | 18 | `Let me in the bathroom.vmd`，偏移 1,047,434，声明需要 29,300,097,024 字节，余 61。 |
| 表情 | 6 | `Motion0.vmd`，偏移 22,890,807，到文件末尾仍缺 4 字节的段计数。 |
| IK 显示 | 5 | `メダロット・ハク.vmd`，偏移 1,137,741，读取 IK 控制器列表时仅余 15 字节。 |
| 骨骼 | 1 | `into the unknown (panic at the disco ver).vmd`，偏移 54，声明需要 11,235,975 字节，余 4,405,923。 |
| 签名 | 1 | `phuthon.vmd`，前 30 字节与两种已知签名均不匹配。 |

独立 Python 读取器按库内路径 SHA-256 排序抽样，候选集包括解析失败的文件。200 份 PMX 的模型名、顶点数、骨骼数、表情数逐项一致。200 份 VMD 中，197 份的目标名、最大帧号与六段计数逐项一致，另 3 份均被两端拒绝。额外核对了全库 4 份 PMX 2.1。Blender 的 MMD Tools 4.5.14 独立读取 24 份 PMX 2.0，96 个字段均一致。

按声明变体统计，227 份模型缺少贴图，120 份角色标准骨骼不齐全，其中 24 份角色同时缺图。若计入随附文件，缺图涉及 229 份模型，标准骨骼不齐全涉及 211 份角色。采集前后逐一核对路径、修改时间和内容摘要，8,824 份 manifest 全部一致。

---

## 4. 依赖

[工作区](../Cargo.toml)统一声明 Rust 版本和共享依赖。[核心库清单](../crates/kagura-core/Cargo.toml)列出直接依赖与特性，锁定版本见 [Cargo.lock](../Cargo.lock)。

| 用途 | crate |
|---|---|
| JSON | `serde`、`serde_json`（`preserve_order`、`raw_value`） |
| 模型与动作文本解码 | `encoding_rs` |
| Schema 校验 | `jsonschema`，离线解析 Draft 2020-12 和跨文件 `$ref` |
| SQLite | `rusqlite`（`bundled`） |
| 哈希 | `blake3`。归档工具与测试使用的 `sha2` 列在开发依赖中。 |
| 路径与大小写比较 | `dunce`、`unicase` |
| 编辑日志与原子替换 | `chrono`、`uuid`、`tempfile` |
| 桌面类型导出 | `bindings` 特性启用 `ts-rs` |
| 错误 | `thiserror` |

---

## 5. 对照测试

[export_golden.py](../tools/export_golden.py) 导出的 2026-11-24 初始对照数据保留在仓库内。下表的文件路径相对于 [crates/kagura-core/tests/](../crates/kagura-core/tests/)。

| 文件 | 内容 | 来源 |
|---|---|---|
| `golden/safe.jsonl` | 库里出现过的所有作者、名称、歌名、作曲者、版本、后缀 → `safe()` 的结果 | `plan.safe` |
| `golden/destination.jsonl` | 8,824 份记录的 id → 期望目录 | `plan.destination` + `known_songs` |
| `golden/scan_summary.json` | 记录数（按类型）、跳过项清单 | `plan.iter_library_metadata` |
| `fixtures/valid.json`、`fixtures/cases.json` | 合法样本和修改后的校验结果 | [Schema 对照测试](../crates/kagura-core/tests/schema_parity.rs) |
| [../src/naming.rs](../crates/kagura-core/src/naming.rs) | 保留名、末尾点和空格、全角空格、UTF-16 截断边界、全是非法字符 | 手写单元测试 |

- `golden/` 保存命名结果、目录映射与扫描摘要。Schema 校验样本单独保存在 `fixtures/`。
- 日常测试使用 `fixtures/mini_library/` 及临时副本，覆盖外来 `info.json`、保留目录和同名但格式不同的 manifest。重解析点由测试临时创建。
- [index_real/live_baseline.rs](../crates/kagura-core/tests/index_real/live_baseline.rs) 在初始目录映射上应用 [复核决定](reviews/)，默认对应 2026-12-22 收尾后的 8,550 份记录。调整文档目录时要保留编译期引用的 JSON 清单。
- [index_real/main.rs](../crates/kagura-core/tests/index_real/main.rs) 集中管理四项真实库测试。日常只用 `cargo test --locked -p kagura-core --test index_real -- --ignored --list` 核对名称。实际运行条件见[交接记录](handoff-20261222.md#复核真实库基线)。

---

## 6. M3 验收记录

| 步骤 | 内容 | 验收 |
|---|---|---|
| 1 | 建 workspace、复制 schema、写 `export_golden.py` 导出标准答案 | 标准答案文件生成 |
| 2 | `consts` + `naming` | `safe.jsonl` 和边界用例全部一致 |
| 3 | `manifest` + `schema` | 8,824 份全部通过校验；读后写回与原文件字节一致 |
| 4 | `layout` + `scan` + `song_map` | `destination.jsonl`、`scan_summary.json` 全部一致 |
| 5 | `check` | 对真实库输出零问题；对测试库能报出每一种预设问题 |
| 6 | `index` | 全库建索引的时间、增量更新、全文搜索日文和中文 |
| 7 | Tauri 命令：扫描、列表、筛选、详情、打开文件夹 | 界面能浏览全库 |
| 8 | 编辑 manifest（标签、评分、简评），带校验和日志 | 改动可撤回 |

M3 已于 2026-11-24 完成。各步骤的提交见[里程碑](plan/PLAN.md#6-里程碑)，后续的测试隔离和目录整理见[归档记录](archive/refactoring.md#本轮验证记录)。

---

## 7. 兼容性结论

- [Schema 对照测试](../crates/kagura-core/tests/schema_parity.rs)核对内嵌 schema 编译、合法样本、Python 校验结果和校验前后的原始值。
- 作者目录与歌曲保留名使用 `unicase` 的 Unicode 大小写折叠。SQLite 短词搜索走 LIKE，大小写折叠限于 ASCII。
- 2026-11-24 初始对照的 8,824 份记录全部位于预期深度。扫描按 [layout](#32-layout) 规定的层级识别资产。
