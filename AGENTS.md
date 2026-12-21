# Robin Engine 开发约定

本文件适用于整个 Rust 工作区。先读 [README.md](README.md) 了解当前行为，再按任务查阅[技术计划书](docs/robin-engine-plan.md)。计划书中的模块、实验目标和排期均为设计提案。每次只实现当前任务指定的范围。

## 从哪里开始

| 改动 | 主要文件 | 重点检查 |
| --- | --- | --- |
| 剧本格式、错误信息 | [story.rs](crates/robin-core/src/story.rs) | 入口、引用完整性、空字段、重复 ID、可达性和兼容性 |
| 前进、分支、回退 | [lib.rs](crates/robin-core/src/lib.rs)、[剧情测试](crates/robin-core/tests/story.rs) | 非法操作保持状态，回退后可以改选，重开清空历史 |
| 打字效果与按键 | [playback.rs](crates/robin-player/src/playback.rs)、[app.rs](crates/robin-player/src/app.rs) | 一次输入只产生一次有效操作，空闲窗口保持休眠 |
| 文字、布局与点击 | [ui.rs](crates/robin-player/src/ui.rs)、[canvas.rs](crates/robin-player/src/canvas.rs) | 字形收集、换行、显示和命中区域一致 |
| GPU 管线 | [renderer.rs](crates/robin-player/src/renderer.rs)、[sprite.wgsl](crates/robin-player/src/sprite.wgsl) | 顶点布局、绑定槽、颜色空间、透明顺序和视口 |
| 命令行与示例 | [main.rs](crates/robin-player/src/main.rs)、[last-frame.json](assets/last-frame.json) | 内嵌与外部剧本均可加载，`--check` 不创建窗口 |

## 实现原则

- `robin-core` 只处理剧情数据和确定性的状态迁移。保持其测试不依赖窗口、GPU、字体、真实时钟或音频设备。计时、呈现和文件读取放在 `robin-player`。
- `Story` 经校验后供多个 `Session` 共享。外部数据用稳定 ID 引用节点，运行时数组下标只对当前剧本实例有效。扩展 JSON 字段时同时更新解析、校验、示例及兼容性测试。
- 保留逐字显示的输入语义。台词还没显示完时，推进键先补全文字。分支只能显式选择。对中文和组合字符使用字素边界，测试用注入的时间点，避免依赖真实等待。
- 新增固定界面文字时同步检查 `ui::UI_TEXT`。当前画布会预收集字形，遗漏字符会影响测量或绘制。修改绘制区域时复用相同的命中计算，并覆盖缩放和黑边。
- 保持绘制顺序。修改 Rust 顶点属性或绑定时核对 WGSL 声明。图形改动要区分编译通过、窗口启动和实际画面验证。
- 遵循根目录 `Cargo.toml` 的 Rust 2024、MSRV 1.88 与 `unsafe_code = "forbid"`。沿用现有错误处理方式，核心返回可区分的错误，播放器补充文件或设备上下文。依赖变更时检查 `Cargo.lock`。
- 优先采用能独立测试的小改动。只有当本次任务依赖新增模块、crate 或第三方库时再引入它们。

## 验证

在仓库根目录执行相关检查。默认成员只有 `robin-player`，完整回归需指定 `--workspace`。

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo run --locked -- --check assets/last-frame.json
```

- 核心逻辑可先跑 `cargo test -p robin-core --locked`。修复缺陷时保留能复现问题的最小测试。
- 仅改文档时检查相对链接，确认命令与本地程序一致。若改动 README 剧本示例，将它保存在被忽略的 `target/` 下并用 `--check` 验证。
- 需要手动验证播放器时，用 `cargo run --locked` 检查中文显示、快速补全、两条分支、回退改选、隐藏恢复及窗口缩放。设备或字体条件不足时说明未验证的项目。
- 性能改动记录构建模式、硬件、图形后端、输入轨迹、对照策略和样本数。将估算、目标和实测数据分开。不要把 CPU 提交耗时写成 GPU 执行耗时。

## 提交内容

- 用户文档与界面文案以简体中文为主，代码标识符沿用英文。可见行为变化时同步更新 README，未来设计写入计划书。
- 保留当前任务以外的本地改动。检查待提交差异，避免带入 `target/`、系统字体、凭据、本机绝对路径或临时性能采集结果。
- Robin 取名自《崩坏：星穹铁道》中的知更鸟。示例使用原创角色与场景，添加素材时说明来源。
