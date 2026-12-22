# Robin Engine

用 Rust 编写的轻量级 Galgame 引擎原型。剧情运行时可以脱离图形窗口独立测试，桌面播放器通过 winit 和 wgpu 展示对白与分支。

[运行示例](#运行示例) · [编写剧本](#编写剧本) · [AI NPC 与动态叙事计划书](docs/robin-engine-plan.md) · [开发约定](AGENTS.md)

![《最后一格》的场景插画。黄昏的海边车站，夏澄带着相机转身望向站台。](assets/platform.png)

> “第三十六张，一直给你留着呢。想好要拍什么了吗？”

内置短篇[《最后一格》](assets/last-frame.json)有 9 个节点、2 个结局。走到第三段对白，选一个拍照方式，再按左方向键回到分支，就能试试另一个选择。

引擎名 **Robin** 取自《崩坏：星穹铁道》中的角色 **知更鸟（Robin）**。这是独立开发的个人项目，示例使用原创人物和剧情。

## 运行示例

项目使用 Rust 2024，工作区声明的最低 Rust 版本为 1.88。已在 Windows x64、Rust 1.93.1 上构建。启动播放器需要支持 wgpu 的图形设备和中文字体。

```sh
git clone https://github.com/AI1379/robin-engine.git
cd robin-engine
cargo run --locked
```

如果已在仓库根目录，只需运行最后一行。播放器默认使用编译时嵌入的剧本和[车站插画](assets/platform.png)。

| 操作 | 键盘 | 鼠标 |
| --- | --- | --- |
| 补全正在显示的台词，再次操作进入下一句 | 空格、Enter、→ | 左键单击画面 |
| 选择分支 | 数字键 1–4 | 单击选项 |
| 回退一段 | ←、Backspace | 右键或单击「回退」 |
| 从头开始 | R | 单击「重来」 |
| 隐藏或恢复界面 | H | 单击「隐藏」，再单击画面恢复 |
| 退出 | Esc | 关闭窗口 |

若启动时提示缺字或找不到字体，可在当前 PowerShell 会话中指定本机已有的中文字体。

```powershell
$env:ROBIN_FONT = "C:\Windows\Fonts\msyh.ttc"
cargo run --locked
```

## 编写剧本

将下例保存为 UTF-8 编码的 `story.json`，即可在同一张场景图上播放自己的故事。

```json
{
  "title": "末班车",
  "start": "platform",
  "nodes": [
    {
      "id": "platform",
      "speaker": "夏澄",
      "text": "末班车要来了。我们去哪儿？",
      "then": {
        "choices": [
          { "label": "去冲洗照片", "to": "train" },
          { "label": "再看一会儿海", "to": "sea" }
        ]
      }
    },
    { "id": "train", "text": "我们赶在关门前跳上了车。", "then": { "goto": "print" } },
    { "id": "print", "text": "一小时后，我们拿到了第一张合影。", "then": "end" },
    { "id": "sea", "text": "列车带走了站台上最后几位旅客。", "then": "end" }
  ]
}
```

先校验剧情图，再启动播放器。传入外部文件路径后，修改剧本只需重新启动播放器。

```sh
cargo run --locked -- --check story.json
cargo run --locked -- story.json
```

- `start` 指向入口节点。每个节点都有唯一的 `id`、正文 `text` 和后续动作 `then`。省略 `speaker` 时显示旁白。
- `then` 可写成 `{"goto":"目标 ID"}`、带有 `label` 和 `to` 的 `choices` 列表，或字符串 `"end"`。允许由玩家逐步推进的循环。
- `--check` 无需图形窗口，会报告格式错误、重复 ID、无效跳转、无法从入口到达的节点及空选项列表。启动播放器时还会检查字形是否齐全、文字能否放入界面。

## 当前实现

| 模块 | 负责的工作 |
| --- | --- |
| [robin-core](crates/robin-core/src/lib.rs) | 校验剧情图，为每次游玩维护独立的节点位置与回退历史 |
| [播放与输入](crates/robin-player/src/playback.rs) | 按 Unicode 字素簇逐步显示台词，区分补全文字、推进与选择 |
| [画布](crates/robin-player/src/canvas.rs)与[渲染器](crates/robin-player/src/renderer.rs) | 将场景图、字形和界面图形放入同一张图集，按顺序绘制到等比缩放的 1280 × 720 逻辑画布 |
| [窗口事件](crates/robin-player/src/app.rs) | 响应输入和尺寸变化，逐字显示时按时唤醒，画面静止后等待事件 |

原型使用一张合成场景图和固定的 2048 × 2048 图集。每个节点最多显示两行正文、四个选项。独立立绘、存读档、音频及异步资源加载尚未实现。

## 下一阶段 · AI NPC 与动态叙事

以下是设计提案。当前版本仍按固定剧本运行，无需模型或密钥。

如果玩家已经和夏澄约定不露脸，再说“给我们俩留一张吧”，她能否主动想到拍两个人的影子？如果列车已经挡住夕阳，她又该如何回应？

- [项目计划书](docs/robin-engine-plan.md) 说明如何借鉴 Nahida Bot 的角色记忆、模型路由和演出设计，让引擎负责规则、确认与回退。
- [《最后一格》交谈场景与验收用例](docs/last-frame-scenarios.md) 用三个起点验证同一句输入的不同后果，覆盖撤约、断网与离线重放。
- [渲染与资源调度](docs/scene-streaming.md) 说明动态字形、立绘与场景加载怎样配合可取消的模型请求。

## 开发与验证

以下命令从仓库根目录执行。默认工作区成员是播放器，运行全部测试时需带上 `--workspace`。

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo run --locked -- --check assets/last-frame.json
```

只修改剧情逻辑时，可用 `cargo test -p robin-core --locked` 运行[剧情回归测试](crates/robin-core/tests/story.rs)。

## 素材来源

示例场景 `assets/platform.png` 由 OpenAI 内置图像生成工具 imagegen 生成。播放器读取本机字体，仓库不分发字体文件。

<details>
<summary>原始场景提示词</summary>

Use case: illustration-story
Asset type: full-bleed 16:9 landscape background CG for an original Chinese visual novel. 2048x1152, wide cinematic composition, no borders.
Primary request: Create one stunning hand-painted anime feature-film still, a fleeting reunion at a quiet seaside railway platform in late summer at golden hour. The viewer is the person being greeted. On the RIGHT, a young adult woman about 24 years old, expressive amber-brown eyes, dark blue-black chin-length windblown bob with one small coral hairpin. She wears an ivory short-sleeved blouse with a muted teal sailor-style scarf tied loosely, a tan shoulder strap and a small vintage silver film camera hanging on a brown leather strap at her chest. Relaxed three-quarter pose, head turned to meet the viewer with an affectionate, slightly mischievous smile. A strong breeze lifts her hair and scarf to the right. Precise and elegant character drawing, nuanced expression, gentle blush, warm orange rim light, detailed eyes. Waist-up medium shot, top of her head near y=9%, her eyes near x=68%, y=32%, face clearly large, entirely visible, her silhouette occupying the right third.
Scene/backdrop: Past the sunlit empty platform and a simple railing an extraordinarily beautiful sparkling turquoise ocean on the LEFT leads to a distant headland with a tiny white lighthouse. A few distant gulls, magnificent tall sunlit peach and cream cumulus clouds against deep gradient blue, amber light glints on water. The dark underside of a weathered station canopy peeks in from the upper right edge, with station posts receding in perspective, overhead catenary wires. Simple shadowed foreground along the bottom quarter where a dialogue overlay will be added separately. Full scenery across frame. Luminous, nostalgic, romantic, full of air and distance. Carefully composed color masses, exquisite crisp ink lines and cel shading on character, richly textured painterly background, gorgeous but restrained warm and cool contrast.
Constraints: Original character and world. Clean art only. Absolutely no words, no signs, no typography, no watermark, no UI, no frame, no logo, no extra people, no montage.

</details>
