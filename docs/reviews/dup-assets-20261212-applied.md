# 2026-12-12 人工确认的 16 组合并记录

16 组全部执行，跳过 0 组，失败 0 组。以 [11 月 24 日的审查报告](dup-assets-20261124.json) 核对原始状态，用 [12 月 12 日逐组决定](dup-assets-20261212-decisions.json) 指定保留、归档 ID 和字段值。7 组连同父歌合并，另外 9 组仅合并资产。共归档 23 份记录，库内从 8,745 份减到 8,722 份。整份重复从 16 组降至 0 组。

## 复核与执行

执行前确认 Kagura 桌面未运行。工具取得桌面索引写锁，另在系统临时目录按磁盘实况重建索引。九项检查均为零。32 份资产的 ID、目录和原始 manifest 字节与报告匹配，原字节按报告保存的 SHA-256 核验。526 个负载路径合计 868,197,528 字节，逐路径重算 BLAKE3，并复核组内内容集合。

7 对跨歌父记录的快照保留了有序 JSON，未单列字节摘要。用原库的两空格、LF、UTF-8 无 BOM 格式重建预期字节，14 份均逐字节匹配。每个父歌仅包含原记录和预期的唯一素材目录。复核索引引用和 Projects 中的 base_assets 后，没有指向退役 ID 的新增入向引用。退役歌的唯一 song 入边来自一起归档的素材。

| 阶段 | 组数 | 同卷移动 | manifest 编辑 | 创建目录 | 归档记录 | 检查 |
|---|---:|---:|---:|---:|---:|---|
| 全量 dry-run | 16 | 28 | 23 | 12 | 23 | 预检通过 |
| 试跑 07、18、25 | 3 | 5 | 4 | 6 | 4 | 8,741 份，0 问题 |
| 剩余 13 组 | 13 | 23 | 19 | 6 | 19 | 8,722 份，0 问题 |

试跑完成后，已核对四份归档记录、36 个负载路径和 141,667,576 字节，撤回预演通过 15 步。继续执行时工具重扫库，按独立日志识别已完成的三组。

## 16 组决定与落盘结果

每份写回都经 schema、文件声明、引用、路径长度、大小写和目标占用校验，以同目录临时文件原子替换。所有写回文件沿用 LF、无 BOM，`updated` 为 `2026-12-12`。原 note 后追加对应归档 ID。模型与场景的旧目录名记入 note。下表路径相对 `Library/`，父歌的最终路径为素材所在的上一级目录。

| 组 | 保留方最终目录 | 决定及核验 |
|---|---|---|
| 04 | `Motions/『プラチナ』-shin'in future Mix-__Unknown/pack_なつき` | 标题去掉 DANCEROIDver。别名为 `nac_platinaDR` 和带 DANCEROIDver 的旧标题。作者 なつき。保留父歌 ID，原有 related[0] 仍正确指向它。 |
| 07 | `Stages/本生印/京都花火祭` | 作者键为本生印，readme 与 PMX 原文均署名 `本生印。@宮大工P`，原文写入 note。保留「红龙舟（有内室）」旧名，增加红龙舟标签及館船能单独载入的说明。 |
| 18 | `Motions/Calabria 2007_Enur/pack__Unknown` | 标题 Calabria 2007，composer 为 Enur。唯一别名为 Calabria2008~。 |
| 25 | `Motions/Yume Yume Live__Unknown/pack__Unknown_Yume Yume Live Motion` | Lip Only.vmd 改为 face。按指定文字写入「含口型键约 1,175 个与 4 个眨眼键，另一份曾标为 lip」。原始记录中，保留侧 Lip Only.vmd 原为 lip，归档侧同内容的 Morph0.vmd 原为 face。2026-12-12 已通过编辑事务更正 note 中写反的角色对应关系，保留原合并日期与归档 ID。 |
| 40 | `Motions/いのちのいぶきダンス__Unknown/pack_monotama_go` | 别名 いのちのいぶき，素材作者 monotama_go，source.url 为 `https://fantia.jp/posts/1606963`。 |
| 44 | `Motions/SexyMi__Unknown/pack__Unknown` | 保留 SexyMi，加入别名 SexiMi。 |
| 57 | `Motions/The Zombie Song_Stephanie Mabey/pack_Sweet B.Girl` | composer 为 Stephanie Mabey，素材作者 Sweet B.Girl，收录两个旧下载名称。 |
| 63 | `Motions/I won't say I'm in Love__Unknown/pack__Unknown_I won't Say I'm in Love` | 将原 _General 素材的 song 设为既有歌曲 ID，移动到对应歌下，归档原 pack。 |
| 69 | `Models/Characters/维他ViTA Shiro/TDA UK Lolita Dress Stardust V3 Silver` | 采用成品说明 `TDA UK Lolita Dress Stardust Ver3.00[Silver]Readme(维他ViTA Shiro).txt`，modify、redistribute、commercial 均为 false。 |
| 71 | `Models/Characters/じーん/Tda式ルカ モリガン風 Ver1.05 Nude` | 保留 じーん 侧及其原授权和原始来源说明，补入 tdalukanude 旧名。 |
| 74 | `Models/Characters/Xoriu/TDA Electric Love Miku` | 署名 Xoriu，license 仅含 `Readme (Xoriu).txt`。写入「另一份目录名为『原画』，内容相同」。 |
| 79 | `Models/Characters/_Unknown/TDA Sailor Haku` | 保留无后缀目录，预览为 haku.png，modify 为 null，保留 readme 路径。 |
| 80 | `Models/Characters/_Unknown/Tda Sexy Bunny （短裤版）` | 作者键保留 _Unknown。直接核对 PMX 原文，author 依次为 Tda、WYKP、花僧逗奶、大狗头、iRon0129、DOA5。 |
| 89 | `Stages/_Unknown/包厢舞台` | 唯一主变体为 `STAGE21/カスタム少女.pmd`，`drinks/カスタム少女.pmd` 列入 parts，role 为 prop，optional 为 true。加入酒馆标签。 |
| 90 | `Motions/AS IF IT'S YOUR LAST(SHORT (Cookies X Cream))__Unknown/pack__Unknown` | edition 为 SHORT (Cookies X Cream)，composer 为 _Unknown，两个原题收入别名。 |
| 93 | `Motions/Freakum Dress_Beyoncé/pack_nn` | composer 为 Beyoncé，别名为带「洋楽モーション」的原长名，素材作者 nn，补入 Freakum Dress_readme.txt。 |

## 验收与撤回

- `check_library` 九项均为 0。库存为模型 2,016、场景 1,353、歌曲 2,213、动作素材 3,140。
- 101,145 个负载路径的哈希均已缓存。整份重复 0 组，严格子集 293 对。默认文件级报告还有 8,507 个重复内容组。
- 逐一复核全部 23 份写回的字段、原始格式和日志的前后字节，核对 23 份归档的 manifest 原字节与修改时间。归档负载 263 个路径，共 434,098,764 字节。迁移完成后再从保留与归档两侧重算 526 个负载的 BLAKE3，全部通过。其余 8,699 份库内记录的路径、内容摘要和修改时间与执行前一致。
- 归档根为 `G:\MMD\_Duplicates\dup-assets-20261212\`，下面沿用 Library 内相对路径。退役歌与所属素材作为完整目录一次移动。
- 日志为 `G:\MMD\_design\migration_runs\dup-assets-20261212\log.jsonl`，共 95 行，包含每组开始和提交标记、28 次移动、23 次写回与 12 次建目录。日志记录移动源和目标、写回前后的完整 UTF-8 文本与 BLAKE3。
- 撤回 dry-run 共 63 步，全部通过。再次应用的 dry-run 识别 16 组已完成，待执行 0 步。临时 mini_library 上已实际验证嵌套父歌归档、保留目录两级改名、额外文件拒绝和按日志逐字节恢复。
- Rust 格式检查与全工作区 Clippy 通过。设置 `KAGURA_LIBRARY=G:\MMD` 并启用 ignored，72 项测试通过。旧基线可用 `KAGURA_LIBRARY_SNAPSHOT=20261124` 或 `20261126` 选择。

`--reviewed` 选择本次决定和独立日志。以下命令分别复核已应用状态和预演本批次撤回。

```powershell
cargo run -p kagura-core --release --example apply_dup_merge -- docs/reviews/dup-assets-20261124.json --reviewed --dry-run
cargo run -p kagura-core --release --example apply_dup_merge -- --reviewed --undo --dry-run
```

正式撤回时保留 `--reviewed --undo`，移除 `--dry-run`。执行后重新扫描索引。
