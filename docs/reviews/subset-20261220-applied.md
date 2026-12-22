# 2026-12-20 严格子集归档记录

[复核报告](subset-review-20261220.md) 的 **30 对自动候选全部完成，跳过 0 对，失败 0 对**。库内从 8,722 份记录减至 8,692 份。严格子集从 293 对减至 263 对，余下的 B 类 127 对、C 类 119 对、D 类 17 对与原报告按双方 ID 逐对一致。

## 归档清单

序号沿用 [报告 JSON](subset-review-20261220.json) 的 `pairs[].rank`。每对保留 `larger_id`，将 `smaller_id` 的整个目录移到 `G:\MMD\_Duplicates\subset-20261220\` 下，沿用 `Library\` 内相对路径。报告中 `subset-review-20261220` 为示意批次名，本次按指定的 `subset-20261220` 归档。

| 类别 | 执行序号 | 对数 | 负载文件 | 负载字节 |
| --- | --- | ---: | ---: | ---: |
| A1 预览图 | 001、003、006、008、012、015、016、026、027、052、053、060、065、071、079、083、089、096、102、103、110、127、129 | 23 | 1,076 | 1,276,804,925 |
| A2 说明或许可文档 | 068、140、142、146、147、150 | 6 | 44 | 227,845,210 |
| A3 同一录音的另一种编码 | 181 | 1 | 3 | 17,607,208 |
| 合计 | | **30** | **1,123** | **1,522,257,343** |

按资产类型归档了 23 个模型、1 个场景、6 个动作素材。加上 30 份原始 manifest，隔离目录实有 1,153 个文件，共 1,522,273,282 字节。同卷移动保留了全部原始数据，没有删除文件或释放约 1.42 GiB 的负载空间。

## 复核和分批执行

执行前确认 Kagura 桌面未运行，归档目录和日志目录均不存在。迁移工具取得桌面索引写锁，在临时目录重建索引。8,722 份资产、101,145 条负载路径和 2,725 条 ID 引用与执行前的桌面缓存一致。

30 对共 60 份资产。双方 ID、目录、manifest 值及原始字节的 SHA-256 和 BLAKE3 均与报告相符。逐路径复算 2,278 个负载文件、3,048,679,400 字节的 BLAKE3，30 对均满足非空的严格包含关系。没有入向 ID 引用指向子集，父歌也没有指向待移动目录的文件路径。当前 `G:\MMD\Projects` 不存在，未核验库外工程引用。

预检按组在内存模拟移动、写回和目录占用，检查 schema、声明文件、引用、大小写冲突、重解析点和含根路径的 240 个 UTF-16 单元上限。真实执行分两次，各自重新扫描和校验。

| 阶段 | 对数 | 移动 | 写回 | 建目录 | 结果 |
| --- | ---: | ---: | ---: | ---: | --- |
| 全量 dry-run | 30 | 31 | 5 | 25 | 全部通过，未写入资产库 |
| 试跑 001、129、181 | 3 | 4 | 1 | 8 | 8,719 份记录，0 问题，290 对子集 |
| 余下候选 | 27 | 27 | 4 | 17 | 8,692 份记录，0 问题，263 对子集 |

试跑归档 124 个负载文件、285,349,458 字节。两侧复算、索引重建与 13 步撤回预演通过后，再次预演识别出 3 对已完成，余下 27 对共归档 999 个负载文件、1,236,907,885 字节。

## 保留方与归档方抽查

下表左侧路径相对本批归档根，右侧相对 `Library/`。括号内是子集和父集各自的负载文件数。核对时同时检查 ID、完整字段和路径，以区分 #129 复用的目录。

| 序号 | 归档子集 | 保留父集 | 实际字段和入口 |
| --- | --- | --- | --- |
| 001（110 / 111） | `Models/Characters/InoriAruma On DeviantArt/Tda Luka Long Pajama Shirt` | `Models/Characters/InoriAruma On DeviantArt/Tda Luka Long Pajama Shirt (巡音模型)` | 父方保留 `preview.png`、`预览.jpg`，manifest 原字节不变。 |
| 052（34 / 35） | `Models/Characters/_Unknown/TDA White skirt Miku Ver1.0` | `Models/Characters/MMD大狐狸丶/TDA White skirt Miku Ver1.0` | 补 `name_original` 为 `TDA White skirt Miku Ver1.0`。 |
| 068（27 / 28） | `Models/Characters/Yami Sweet/Tda Bella Miku` | `Models/Characters/Yami Sweet/Tda 美しい ミク` | `license.readme` 已为 `ReadME.txt`。按报告在 note 记录英文基础规约 `Tda Bella Miku/readme_English.txt` 和成品说明的位置。 |
| 127（11 / 12） | `Models/Characters/_Unknown/剑三明教破军套1.0α版` | `Models/Characters/植物/剑三明教破军套1.0α版` | `preview` 增加 `预览.jpg`。 |
| 129（11 / 12） | `Stages/ツチネコ/ストライプ壁ステージ` | `Stages/ツチネコ/ストライプ壁ステージ` | 先归档 `01M81T0AW6A83X1Y7YWP6A1798`，再将 `01M81T0AWB2Q2745NDSNSRKWDQ` 的 key.name 和目录名去掉 ` (1)`。保留原 note 和 `4273163i.jpg`。 |
| 142（4 / 5） | `Motions/耐久前後運動(紳士向け__Unknown/pack__Unknown_耐久前後運動(紳士向け)` | `Motions/耐久前後運動(紳士向け__Unknown/pack__Unknown` | `license.readme` 新增 `説明.txt`，未增加许可布尔值。 |
| 181（3 / 4） | `Motions/Broken__Unknown/pack__Unknown` | `Motions/Broken__Unknown/pack_ureshiiiiii` | 父方保留两条 VMD、WAV 和 MP3，manifest 原字节不变。 |

仅 #052、#068、#127、#129、#142 的保留方有字段变更。5 份均以同目录临时文件原子替换，沿用 UTF-8 无 BOM、LF 和末尾换行。`updated` 为 `2026-12-20`，在应用报告字段后向 note 追加 `2026-12-20 归档子集 <子集 id>（内容为本资产子集）`。其他 25 份保留方、6 份父歌及 30 份归档 manifest 维持原始字节。

## 执行后验证

- `check_library` 九项均为 0，扫描跳过 0。模型 1,993、场景 1,352、歌 2,213、动作素材 3,134。
- 逐一核对 30 个归档目录和 30 个保留目录，重新读取双方 2,278 个负载文件，BLAKE3 与报告全部匹配。库内其余 8,687 份未编辑记录的目录、时间戳、大小和 manifest 摘要与执行前一致。所有存续负载的相对文件名、大小及 mtime 一致。
- 剩余 2,719 条 ID 引用与原引用剔除已归档素材的 6 条出边后完全一致，无悬空引用。增量更新桌面索引，100,022 个文件均有哈希。整份重复 0 组，严格子集 263 对，与独立重算结果相同。重跑全批 dry-run 显示已完成 30 对、待执行 0 对。
- `cargo fmt --all --check`、`cargo clippy --workspace --all-targets -- -D warnings` 均通过。设置 `KAGURA_LIBRARY=G:\MMD` 运行 `cargo test --workspace -- --include-ignored`，74 项通过。真实库测试默认基线为本批之后，`KAGURA_LIBRARY_SNAPSHOT=20261212` 可选归档前基线。
- 临时 mini_library 实际验证了原目录重占、保留方免写、BOM 与 CRLF 保留、日志重开及逐字节撤回。相等集合、哈希变化、工程新增引用、目标已占用和人工候选均被拒绝。

## 日志和撤回

`G:\MMD\_design\migration_runs\subset-20261220\log.jsonl` 共 121 行。30 条开始、30 条提交、61 条操作记录，与本批全部移动、建目录和写回逐一吻合。5 条写回记录均含完整前后文本和 BLAKE3。执行完成时日志 SHA-256 为 `2476fb2fd099cbb4c4b37bdd561be1945477b45d3e245a11dd8d8f5b41b6cdb8`。

使用 `crates/kagura-core/examples/apply_dup_merge/main.rs` 的 `--subset` 选择本批日志。在仓库根运行下面两条命令，可分别复核已完成状态和预演整批撤回。

```powershell
cargo run -p kagura-core --release --example apply_dup_merge -- docs/reviews/subset-review-20261220.json --subset --dry-run
cargo run -p kagura-core --release --example apply_dup_merge -- --subset --undo --dry-run
```

撤回预演通过 61 步，包含 31 次反向移动、5 次写回和 25 个目录的移除。本次未执行真实库撤回。正式撤回前先关闭桌面应用并复核预演结果。只有需要恢复整批时才从第二条命令移除 `--dry-run`，保留 `--subset --undo`。撤回后重新扫描索引。
