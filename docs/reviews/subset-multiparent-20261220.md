# 多个父集对应同一子集的人工确认 · 2026-12-20

**建议四组分别归入 #075、#086、#113、#121。** 每组只归档一个子集，所有候选父集都保留。未选中的五个父集原位不动。八张图与一份缓存都留在各自包内。未执行任何操作，等待人工确认。

| 原报告序号 | 子集 | 建议承接 | 选择依据 | 保留原状的其他父集 |
| --- | --- | --- | --- | --- |
| 074 / 075 | Tda Maid Haku | **#075** | 原目录全名、PMX 文件名和改模署名一致，预览更大 | #074 |
| 086 / 087 / 164 | TDA追加单马尾 | **#086** | 和子集的迁移前末级目录同名，预览已登记，改造说明可读 | #087、#164 |
| 113 / 114 | Nendoroid Momo | **#113** | 同层同批、名称不含分类后缀、预览更大 | #114 |
| 121 / 122 | Nendoroid Teto Version 2 | **#121** | 同层同批、无分类后缀，模型内嵌版本一致 | #122 |

## 优先确认

1. **单马尾的作者目录。** 成品说明署名「山本」，同一联系账号也见于库内「やまもと」的署名资料。建议 #086 用已有作者目录 `やまもと`，名称恢复为 `TDA追加单马尾`。若暂缓改作者，仍可单独确认 #086 为归入对象。
2. **旧工程的文件路径。** 如果库外有使用旧模型的工程，优先检查 `Nendoro_FT_Teto_3.pmd`。#121 的对应文件叫 `teto.pmd`。还应检查 #086 现目录和四个拟归档目录。库内未发现指向这些 ID 的引用，`G:\MMD\Projects` 不存在，无法排除外部路径依赖。
3. **两个许可指针。** 建议 #075 和 #086 都把 `license.readme` 指向成品说明。上游说明全部保留，现有许可布尔值不变。文中仅摘记文件中的使用条件，具体限制以原文为准。

无需再打开模型区分版本。四组均为 `model / character`，无动作素材或父歌。各组内主模型字节相同，子集的全部内容恰好是各候选父集共有的内容。父集各多一个不同文件，没有新增表情、镜头、骨骼、模型变体、必需贴图或说明。现有证据支持将子集视为少了附件的同一模型包，没有发现值得独立保留的基础版本。选定的是今后的编目入口，复制先后无法确定。

## 核实范围

- 从[原始报告](subset-review-20261220.json)按双方 ID 回查 9 对，重读 13 份 manifest，核对 SHA-256、BLAKE3 和字段。273 个负载文件共 188,170,991 字节，逐路径重算 BLAKE3，全部匹配。四个子集合计 **80 个文件、51,526,424 字节（49.14 MiB）**，每个子集只计一次。
- 读取 PMX / PMD 文件头，按哈希对齐异名文件，核对 168 个索引贴图槽，全部可解析且组内相同槽位的内容一致。逐张查看八张 JPEG 并核实一份 Windows 缓存。下文的角色和系列来自模型、说明与预览，13 份 manifest 均未填 `character` 或 `series`。
- 逐份比对当前索引对应的 8,692 份磁盘记录。2,719 条 ID 引用均未指向这 13 份资产。其他记录中未见这些 ID 或对应目录文本，也未找到其他模型使用这些目录中的贴图。拟修改的字段已通过仓库 schema 校验，目标由 `layout` 计算，均未发现目录冲突。
- **人工信息适用于下列每一行。** 13 份均为 `classified_by=llm`，没有独立 `author` 列表、标签、评分、简评、来源、原名或人工日期。评分缺失，未当作 0 分。各表列实际 `key.author`、`key.name` 和现有许可。Haku 三份都记录 `modify=true`，没有子集独有的授权或人工标注。
- 当前目录相对 `G:\MMD\Library\Models\Characters\`。原目录取自 `_design/migration_runs/first/batches` 的迁移清单，按移动目标及紧随其后的记录 ID 双重核对。文件时间只作包装线索。下文“同路径”要求相对文件名逐字相同且哈希相同。“同修改时间”按相同内容的文件配对后比较。

## 1. Tda Maid Haku · #074 / #075

**建议归入 #075。** 三条迁移前的末级目录名完全相同。#074 的目录后缀和子集一样属于角色分类，连两处 #U30fb 文件名也相同。#075 恢复了日文中点，现名完整匹配原目录、主文件名和变体标签，且声明了更大尺寸的同角色预览。按编目完整性选 #075，不能由此判断复制先后。

| 身份 | ID | 当前目录 | key.author | key.name | 现有许可 |
| --- | --- | --- | --- | --- | --- |
| 子集 | `01M822G21S0BAN49ANCFMVSHJ1` | `iRon0129/Tda Maid Haku Ver.1.0 by i (Haku)` | `iRon0129` | `Tda Maid Haku Ver.1.0 by i (Haku)` | `readme/Tda様README改訂版.txt`<br>`modify=true` |
| #074 | `01M822G3HAF0NQ0T4CE0FNKBYM` | `iRon0129/Tda Maid Haku Ver.1.0 by i (弱音模型)` | `iRon0129` | `Tda Maid Haku Ver.1.0 by i (弱音模型)` | `readme/Tda様README改訂版.txt`<br>`modify=true` |
| #075 **推荐** | `01M81T6S4AEB65RXDWP7SDZHBZ` | `iRon0129/Tda Maid Haku Ver.1.0 by iRon0129` | `iRon0129` | `Tda Maid Haku Ver.1.0 by iRon0129` | `readme/Tda様README改訂版.txt`<br>`modify=true` |

子集原目录为 `模型/Haku/Tda Maid Haku Ver.1.0 by iRon0129`，含 26 个负载文件，共 8,783,674 字节。每个父集均含 27 个文件。

| 候选 | 原目录 | 同路径 | 同修改时间 | 子集缺少的文件 | 名称和角色匹配 |
| --- | --- | ---: | ---: | --- | --- |
| #074 | `模型/弱音模型/Tda Maid Haku Ver.1.0 by iRon0129` | 26/26 | 26/26 | `预览.jpg`，已登记预览，339×519，17,944 B。正面全身女仆装，银发红眸，与 #075 的服装、姿势相符。 | 同一 Haku，旧分类「弱音模型」与 Haku 相符。26 个共同文件连路径都相同，但现名只保留到 by i。 |
| #075 | `模型/Tda Maid Haku Ver.1.0 by iRon0129` | 24/26 | 26/26 | `预览.jpg`，已登记预览，559×872，33,154 B。同一角色的正面全身图，尺寸大于 #074。两张 JPEG 的字节不同。 | 与迁移前原名、PMX 文件名及标签一致，两份说明使用正常的日文中点。 |

**模型与署名。** PMX 的 Edit 栏与 GBK 编码的 readme/iRon0129.txt 第 1–10 行均署改模 iRon0129。说明将头发、服装、身体和鞋分别归于 coa、saku、agahat 和 KXDDR。原许可指针指向 Tda 的基础模型。三包的六份说明逐份同内容。 主模型内名为 `Tda Maid Haku`，45,872 个顶点、228 根骨骼、61 个表情。组内主文件 BLAKE3 为 `304fc4af8093066183cc56a02c96826a68032f116363183a57002d2f46221ae2`。

#074 与子集的包装最像。#075 的两处路径差异只涉及说明文件名里的 `#U30fb` 和 `・`，六份说明都在。三包主文件同为 `Tda Maid Haku Ver.1.0 by iRon0129.pmx`。目录中的 `by i` 是迁移后的截短形式。

**授权。** 成品说明第 12–18、29–36 行允许改造，禁止原样再配布、商用等，改后配布另有规约及随附全部说明的要求。保留 modify=true，不新增授权布尔值。

**待确认操作。** 将 #075 的 `license.readme` 从 `readme/Tda様README改訂版.txt` 改为 `readme/iRon0129.txt`，保留 `modify=true`。归档子集，#075 不改名。

<details>
<summary>子集完整 manifest · 01M822G21S0BAN49ANCFMVSHJ1</summary>

```json
{
  "format": "kagura-asset-manifest",
  "schema": 1,
  "id": "01M822G21S0BAN49ANCFMVSHJ1",
  "type": "model",
  "kind": "character",
  "key": {
    "author": "iRon0129",
    "name": "Tda Maid Haku Ver.1.0 by i (Haku)"
  },
  "classified_by": "llm",
  "variants": [
    {
      "file": "Tda Maid Haku Ver.1.0 by iRon0129.pmx",
      "label": "Tda Maid Haku Ver.1.0 by iRon0129",
      "main": true
    }
  ],
  "tech": {
    "format": "pmx2.0",
    "vertices": 45872
  },
  "license": {
    "modify": true,
    "readme": "readme/Tda様README改訂版.txt"
  }
}
```

</details>

## 2. TDA 追加单马尾 · #086 / #087 / #164

**建议归入 #086。** 原目录末级名只有 #086 与子集逐字相同。它有已声明的正面预览和两份可读文件名的说明。#087 最接近 PMX 内名，但只多系统缓存。#164 与子集的文件名最接近，侧面图有独立展示价值，应原位保留。按原名、成品说明和预览综合选 #086。

| 身份 | ID | 当前目录 | key.author | key.name | 现有许可 |
| --- | --- | --- | --- | --- | --- |
| 子集 | `01M81T6SXJV26P7ZJZSH1ZDE0K` | `_Unknown/TDA追加单马尾` | `_Unknown` | `TDA追加单马尾` | `tda條README.txt` |
| #086 **推荐** | `01M822G2TSGT15K5SDZ7BEYGD0` | `_Unknown/TDA追加单马尾 (初音模型)` | `_Unknown` | `TDA追加单马尾 (初音模型)` | `tda様README.txt` |
| #087 | `01M81T6SVS7M16CTTWTSB70SH3` | `_Unknown/Tda式アペミクポニテ` | `_Unknown` | `Tda式アペミクポニテ` | `tda様README.txt` |
| #164 | `01M81T6PWJ69WRX11C7BR7Z190` | `_Unknown/miku，单马尾` | `_Unknown` | `miku，单马尾` | `tda條README.txt` |

子集原目录为 `模型/TDA追加单马尾`，含 24 个负载文件，共 33,371,047 字节。每个父集均含 25 个文件。

| 候选 | 原目录 | 同路径 | 同修改时间 | 子集缺少的文件 | 名称和角色匹配 |
| --- | --- | ---: | ---: | --- | --- |
| #086 | `模型/初音模型/TDA追加单马尾` | 22/24 | 24/24 | `预览.jpg`，已登记预览，365×514，24,450 B。初音 Append 正面全身图，已登记预览。 | 原名与子集相同，分类「初音模型」符合 PMX 所述角色。两份说明的日文文件名可读。 |
| #087 | `模型/Tda式アペミクポニテ` | 22/24 | 16/24 | `sph/Thumbs.db`，系统缓存，14,848 B。Windows 缩略图缓存。目录含四个已有 BMP 的缩略图和一条文件夹缩略图，无新增独立贴图或人物预览。 | 日文名与 PMX 内名完全相同，角色相符。新增缓存不足以让它成为首选。 |
| #164 | `模型/miku，单马尾` | 24/24 | 24/24 | `miku，单马尾.jpg`，未登记的预览，351×468，35,099 B。同服装的侧前方全身图，可见单马尾。未登记 preview，未作为贴图引用。建议保留该视角，不移动这份父集。 | 角色和发型符合，且保留了与子集相同的乱码文件名。目录名缺少 TDA 系列线索。 |

**模型与署名。** PMX 说明以 Tda 式初音ミク・アペンド Ver1.00 改成马尾。CP932 解码的山本README.txt 第 5–7 行明确说明这项改造，第 32–37 行给出联系账号 ReYaMa090 和 2012/6/15 山本署名。四包均含这份同哈希说明，子集及 #164 的文件名显示为嶳杮README.txt。旧报告仅凭 PMX 未确认改造者，本次可按成品说明确定为山本。Tda 是基础模型作者。 主模型内名为 `Tda式アペミクポニテ`，22,852 个顶点、186 根骨骼、44 个表情。组内主文件 BLAKE3 为 `ad64a5b5aca46c717ee4cbcc94c43e7e62020e9aa6ce67bebe63c83e0feba26e`。

#164 的共同文件与子集逐路径一致，包括 `tda條README.txt` 和 `嶳杮README.txt`。在 #086、#087 中这两份文件分别叫 `tda様README.txt` 和 `山本README.txt`，内容未变。后者四份的 BLAKE3 都是 `5ee41e4fe4b4e785df02f2d26bd9489c63ffbc8b2ba021e0159acb4044f3ba56`。

#087 的 `sph/Thumbs.db` 目录有四张现有 BMP 的缩略图和一个文件夹缩略图。#164 的 JPEG 在旧报告中用途待定，本次看过原图，确认能清楚展示侧面的单马尾。它不是贴图，保留在 #164 即可。

山本README.txt 中的账号 ReYaMa090 也出现在库内「やまもと」目录的署名表及山本的另一份说明中。建议用已有作者键「やまもと」，note 保留成品原署名「山本」。此判断只针对该模型。 交叉证据在 `やまもと/TDA China Dress haku/readme/readme(kooooi).txt` 第 25 行和同目录 `山本様 README.txt` 第 26、29 行。

**授权。** 山本的说明区分视频或静画用途的改造、改造后有条件配布、禁止原样配布及部分素材移植后配布。另须阅读 Tda 原规约。保留限定条件，不简化成许可布尔值。

**待确认操作。** 将 #086 的 `license.readme` 从 `tda様README.txt` 改为 `山本README.txt`，补入下方 note。归档子集，再将 #086 的 key 改为 `{"author":"やまもと","name":"TDA追加单马尾"}`，拟迁至 `Library/Models/Characters/やまもと/TDA追加单马尾`。

> 单马尾改造原署名为山本（やまもと），基础模型为 Tda 式初音ミク・アペンド Ver1.00。另见 tda様README.txt。

<details>
<summary>子集完整 manifest · 01M81T6SXJV26P7ZJZSH1ZDE0K</summary>

```json
{
  "format": "kagura-asset-manifest",
  "schema": 1,
  "id": "01M81T6SXJV26P7ZJZSH1ZDE0K",
  "type": "model",
  "kind": "character",
  "key": {
    "author": "_Unknown",
    "name": "TDA追加单马尾"
  },
  "classified_by": "llm",
  "variants": [
    {
      "file": "Tda式アペミクポニテ.pmx",
      "label": "Tda式アペミクポニテ",
      "main": true
    }
  ],
  "tech": {
    "format": "pmx2.0",
    "vertices": 22852
  },
  "license": {
    "readme": "tda條README.txt"
  }
}
```

</details>

## 3. Nendoroid Momo · #113 / #114

**建议归入 #113。** 忽略空格、下划线和大小写，#113 与子集同名，二者原先并列在模型根层，收入同一迁移批次。#114 多了泛分类后缀。两份父集都修正了贴图文件名的大小写，#113 的已声明预览尺寸更大，优先用它作编目入口。

| 身份 | ID | 当前目录 | key.author | key.name | 现有许可 |
| --- | --- | --- | --- | --- | --- |
| 子集 | `01M81T6QC2SS8H1N48DYBXR7NH` | `エナメル（ハッチ）さん/Nendoroid Momo` | `エナメル（ハッチ）さん` | `Nendoroid Momo` | 未填 |
| #113 **推荐** | `01M81T6QCAH03H0BXQ5270W0B9` | `エナメル（ハッチ）さん/nendoroid_Momo` | `エナメル（ハッチ）さん` | `nendoroid_Momo` | 未填 |
| #114 | `01M822G26KW9WA35HSFNYNEKBE` | `エナメル（ハッチ）さん/nendoroid_Momo (其它模型)` | `エナメル（ハッチ）さん` | `nendoroid_Momo (其它模型)` | 未填 |

子集原目录为 `模型/Nendoroid Momo`，含 16 个负载文件，共 5,955,625 字节。每个父集均含 17 个文件。

| 候选 | 原目录 | 同路径 | 同修改时间 | 子集缺少的文件 | 名称和角色匹配 |
| --- | --- | ---: | ---: | --- | --- |
| #113 | `模型/nendoroid_Momo` | 8/16 | 0/16 | `预览.jpg`，已登记预览，332×482，26,764 B。桃音モモ，粉发绿帽、白围裙，人物在画面中更大。 | 与子集同层同批，无分类后缀。目录名在忽略大小写和下划线后与子集吻合。 |
| #114 | `模型/其它模型/nendoroid_Momo` | 8/16 | 0/16 | `预览.jpg`，已登记预览，327×367，19,165 B。同角色，俯角较高，与 #113 的地面网格和投影不同。 | 同角色同版，「其它模型」是原分类，未提供更具体的版本信息。 |

**模型与署名。** 三份 PMD 内名均为ねんモモ，日英文注释指向桃音モモ Ver.1.01。建模为エナメル（ハッチ）さん，转换为 suttoko，版权栏列藤本萌々子。三包均无独立 readme，不能由署名推断使用权限。 主模型内名为 `ねんモモ`，12,879 个顶点、101 根骨骼、25 个表情。组内主文件 BLAKE3 为 `e0690c4ab40c6e59cbf582c34fa69b540edd69d786c2f111bb4bc16b41321679`。

两父集各有八处仅大小写不同，分别是 `HAIR.TGA` 和七个 `TOON*.BMP`。父集的 `hair.tga` 与 PMD 材质中的拼写一致。三份主文件都叫 `Nnndoro_Momo.pmd`。两张图的视角不同，另一张继续随 #114 保留。

**授权。** 三方均未填 license，授权未知。

**待确认操作。** 归档子集并保留 #113 的 ID、key、目录和 manifest 原字节。无需改字段。

<details>
<summary>子集完整 manifest · 01M81T6QC2SS8H1N48DYBXR7NH</summary>

```json
{
  "format": "kagura-asset-manifest",
  "schema": 1,
  "id": "01M81T6QC2SS8H1N48DYBXR7NH",
  "type": "model",
  "kind": "character",
  "key": {
    "author": "エナメル（ハッチ）さん",
    "name": "Nendoroid Momo"
  },
  "classified_by": "llm",
  "variants": [
    {
      "file": "Nnndoro_Momo.pmd",
      "label": "Nnndoro_Momo",
      "main": true
    }
  ],
  "tech": {
    "format": "pmd",
    "vertices": 12879
  }
}
```

</details>

## 4. Nendoroid Teto · #121 / #122

**建议归入 #121。** 两份父集的角色和版本同样匹配。#121 与子集同为原模型根层目录，同批迁移，名称没有分类后缀，预览尺寸更大。子集目录的 Version 2 和文件名末尾的 3 均不能证明独立版本。两份父集都将同一模型称为 teto.pmd，保留旧入口的文本线索便于追查外部工程。

| 身份 | ID | 当前目录 | key.author | key.name | 现有许可 |
| --- | --- | --- | --- | --- | --- |
| 子集 | `01M81T6QC7GXFW1ZCQK07W9Y6J` | `エナメル（ハッチ）さん/Nendoroid Teto Version 2` | `エナメル（ハッチ）さん` | `Nendoroid Teto Version 2` | 未填 |
| #121 **推荐** | `01M81T6QC5VQE07SEX1VDY9ZQG` | `エナメル（ハッチ）さん/Nendoroid teto` | `エナメル（ハッチ）さん` | `Nendoroid teto` | 未填 |
| #122 | `01M822G4488G71DD263HYADNC5` | `エナメル（ハッチ）さん/Nendoroid teto (重音模型)` | `エナメル（ハッチ）さん` | `Nendoroid teto (重音模型)` | 未填 |

子集原目录为 `模型/Nendoroid Teto Version 2`，含 14 个负载文件，共 3,416,078 字节。每个父集均含 15 个文件。

| 候选 | 原目录 | 同路径 | 同修改时间 | 子集缺少的文件 | 名称和角色匹配 |
| --- | --- | ---: | ---: | --- | --- |
| #121 | `模型/Nendoroid teto` | 5/14 | 0/14 | `预览.jpg`，已登记预览，428×483，29,257 B。重音テト，红色双钻头发、深色制服，画幅较大。 | 和子集同层同批，无分类后缀，角色和内嵌版本符合。 |
| #122 | `模型/重音模型/Nendoroid teto` | 5/14 | 0/14 | `预览.jpg`，已登记预览，345×375，19,991 B。同角色，俯角较高，与 #121 的发梢角度、网格和投影不同。 | 「重音模型」是角色分类，角色符合，未提供新的版本线索。 |

**模型与署名。** 三份 PMD 内名均为ねんどテト，注释写重音テト贴图版 V1.02。建模为エナメル（ハッチ）さん，转换为 suttoko，版权栏列線与小山乃舞世。三包均无独立 readme。与 Momo 同属一套风格，角色和模型不同，组间不合并。 主模型内名为 `ねんどテト`，7,385 个顶点、108 根骨骼、18 个表情。组内主文件 BLAKE3 为 `1ca7293c79468e226cd5cb764b6c59fb382a2172e646c11ae4bf7d35fbb3a3a7`。

两父集各有八处贴图文件名大小写变化。另有一处主模型改名，子方 `Nendoro_FT_Teto_3.pmd` 对应两边的 `teto.pmd`。三份 PMD 哈希一致，英文内名均为 `Nendoro Teto`，英文注释亦注明 1.02。父方的 `face.bmp` 和 `body.bmp` 与内嵌拼写完全相同。

Momo 与 Teto 的两套预览也能互相印证。#113 和 #121 的文件修改时间同在 2018-09-26 22:59，#114 和 #122 同在 2019-04-14 12:01–12:02（北京时间）。这个规律支持两批归类的解释，不能据此推算发行日期。

**授权。** 三方均未填 license，授权未知。

**待确认操作。** 归档子集，#121 的 key、目录和入口均维持原样。在 note 留下旧名与入口的对应关系，以免把旧目录标识误当成另一个发行版本。

> 归档子集原目录名为「Nendoroid Teto Version 2」，原入口 Nendoro_FT_Teto_3.pmd 与 teto.pmd 内容相同，PMD 注释标为贴图版 V1.02。

<details>
<summary>子集完整 manifest · 01M81T6QC7GXFW1ZCQK07W9Y6J</summary>

```json
{
  "format": "kagura-asset-manifest",
  "schema": 1,
  "id": "01M81T6QC7GXFW1ZCQK07W9Y6J",
  "type": "model",
  "kind": "character",
  "key": {
    "author": "エナメル（ハッチ）さん",
    "name": "Nendoroid Teto Version 2"
  },
  "classified_by": "llm",
  "variants": [
    {
      "file": "Nendoro_FT_Teto_3.pmd",
      "label": "Nendoro_FT_Teto_3",
      "main": true
    }
  ],
  "tech": {
    "format": "pmd",
    "vertices": 7385
  }
}
```

</details>

## 执行边界

[同名 JSON](subset-multiparent-20261220.json) 中，`assets` 保存 13 份快照、负载和来源，`pairs` 保存 9 条逐对比较与同哈希异名映射，`groups[].plan.actions` 是四组各自唯一的操作草案。`merge` 指定保留关系和拟补字段，`quarantine` 只移动对应子集，只有 #086 另有 `rekey`。未选中的父集不参与这些操作。

全部确认后，预计归档四份子集、编辑三份保留方记录，九条关系会随四个子集退出库而消失。`_Duplicates/subset-multiparent-20261220/` 仅为拟用路径，未创建。旧报告与已完成的 30 对自动批次均保持原样。

所有草案均标记 `automatic_draft=false`。现有 `--subset` 命令绑定上次自动批次，不可直接用来执行本报告。若后续获准，需独立的决定输入和撤回日志，写入前重新核对哈希、引用、路径占用及桌面进程。仅对有字段变更的保留方按执行日设置 `updated`，并在 note 追加归档 ID。
