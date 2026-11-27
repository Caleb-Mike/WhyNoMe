# 本机验证记录

日期：2026-11-26。此记录区分已运行验证与待验证项。

## 环境

- Rust 1.100.0 / Cargo 1.100.0。
- niri 26.04，DMS 1.4.4-2.fc44。
- Wayland 会话，`WAYLAND_DISPLAY=wayland-1`，niri IPC 可连接。
- pkg-config：wayland-client 1.26.0、xkbcommon 1.13.1、fontconfig 2.17.0、Vulkan 1.4.341。

## 已验证

| 项目 | 方法 | 结果 |
| --- | --- | --- |
| 构建 | `cargo build` | 成功；GPUI 0.2.2 使用 Wayland 后端 |
| CLI 与目录加载 | `cargo test --locked`、`cargo test --locked --no-default-features` | 两种构建各 8 项测试通过，覆盖覆盖/禁用、重复 ID、版本/字段校验、上下文与序列筛选、初始化不覆盖、长按状态机 |
| 静态检查 | `cargo fmt --check`、`cargo clippy --all-targets -- -D warnings` | 通过 |
| 用户目录初始化 | `whynome init`、`whynome paths`、`whynome validate` | 已创建 `/home/caleb/.config/whynome/config.toml` 与 `shortcuts/`，校验通过；保留已有文件 |
| niri 上下文 | `niri msg --json focused-window` | 能读取真实窗口 app_id；终端工具未自动探测 |
| GPUI 窗口 | 启动 kitty / Ctrl+Shift 预览，按窗口 ID 截图并检查 | 中文、快捷键、动作、来源与预览状态正常显示；关闭后进程正常退出 |
| 普通窗口免焦点 | GPUI `WindowOptions { focus: false, .. }`，比较 niri 焦点 ID | **不满足**：原应用窗口 ID 67 → WhyNoMe 窗口 ID 76；面板进入平铺布局 |
| niri 浮动窗口规则 | `niri validate -c examples/whynome.kdl` | 语法通过；未写入用户配置，尚未验证应用后行为 |
| niri 按下/松开绑定 | 临时 KDL：F12 下分别定义 `press` 和 `release`，仅运行 `niri validate` | **本机不支持**：报 `only one action is allowed per keybind` 与 `press` 为非法 action；未修改真实绑定 |

## 构建兼容处理

GPUI 的间接依赖 `xattr 0.2.3` 引用已从 Linux libc 移除的 `ENOATTR`。项目以 `[patch.crates-io]` 引入 `vendor/xattr`，仅在 Linux/Android 下改用 `ENODATA`。来源、修改范围和许可证见该目录说明。没有修改系统或 Cargo 全局缓存。

## 下一阶段

1. 在目标会话实际应用并验证 `examples/whynome.kdl`：右侧定位、原应用焦点与输入、多显示器行为。规则只禁止打开时自动聚焦，不保证面板永远无法通过鼠标获取焦点，也不等同于 layer-shell。
2. 如果窗口规则不足以满足验收，验证 GPUI 可用的 layer-shell 接入或平台适配补丁。当前 GPUI Wayland 预览走普通 xdg-shell，没有实现覆盖层。
3. 为 niri 26.04 选择可用的事件来源；不能用单次 spawn 或重复触发冒充可靠的按下/松开。裸修饰键监听及保留原快捷键行为仍需独立验证。
4. 将触发适配器连到已实现的长按状态机；监听中断、合成器重连时调用 cancel，隐藏面板并清理状态。
5. 接入 niri/DMS 的用户实际绑定，以及手动终端工具组；之后逐项增加显式终端集成。

参考：[GPUI WindowOptions](https://docs.rs/gpui/0.2.2/gpui/struct.WindowOptions.html)、[niri 窗口规则](https://github.com/YaLTeR/niri/wiki/Configuration:-Window-Rules)、[niri 按键绑定](https://github.com/YaLTeR/niri/wiki/Configuration:-Key-Bindings)、[kitty 默认配置](https://sw.kovidgoyal.net/kitty/conf/)。niri wiki 的 press/release 部分标注为 next release，不能直接套用到本机版本。


## 2026-11-27 更新：紧凑面板与收起交互

- 已在本机 niri 配置增加 `include "whynome.kdl"`，仅匹配 WhyNoMe 的 app_id；原配置备份于 `local/backups/niri-config-before-compact.kdl`。规则使面板靠右浮动、禁止打开时自动聚焦，并提供紧凑初始尺寸。
- GPUI 0.2.2 的客户端 resize 被初始 configure 覆盖，因此应用在自身窗口映射后用 niri IPC 按内容设置宽高与位置，只匹配本进程 PID 和 app_id。
- 实测窗口尺寸：空态 380×159、3 条 442×293、212 条 661×720（逻辑像素）；三种情况都为浮动窗口，并保留原焦点。截图检查通过。长列表已改为虚拟列表，避免预先排版全部条目导致启动卡顿。
- 新增 `watch` 被动输入适配器。触发阈值前的实际快捷键取消提示；面板显示后松开触发键或按其他快捷键立即关闭，且同一次按住期间不重开。
- 10 项单元/CLI 测试、fmt 和 clippy 通过。另用 FIFO 注入 Linux input_event 格式的模拟事件，端到端验证了“松开关闭、实际键关闭且不重开、提前释放不显示、watch 退出清理子窗口”四项。
- 真实设备实测尚未完成：当前用户没有键盘设备读取权限。`watch` 已验证会明确报错退出，不会假装正在监听。未执行 sudo、修改用户组或安装系统权限规则。
- 已有按键数据中的 601 条记录仍通过校验。


## 2026-11-27 更新：默认托盘常驻与三列大字界面

- 默认启动已从手动预览改为状态栏常驻；缺少设备权限时仍保留托盘，明确提示未就绪。用户可右键菜单请求系统 Polkit 认证，成功后自动重试设备读取。未代替用户完成认证，真实键盘测试仍待授权。
- 使用用户配置目录的 flock 锁限制常驻实例；重复启动不会额外注册图标或打开面板。
- 已通过本机 StatusNotifierWatcher 和 DBusMenu 端到端验证：默认启动只有图标、重复启动单实例、托盘暂停、退出以及退出后移除图标。
- 再次通过 FIFO input_event 端到端验证：触发键释放关闭、实际组合键关闭且不重开、提前释放不显示、托盘暂停立即隐藏、恢复后的首次长按生效，以及退出清理面板。
- 列表正文字号从 14 改为 18，仅「快捷键／作用／作用目标」三列；不显示每行的来源路径或附加说明，也不显示底部技术状态文字。来源仍保留于 TOML 与 CLI。
- 三条内容截图检查通过，逻辑尺寸 492×228；空态 492×134，212 条内容达到 820×720 上限后使用虚拟列表滚动。窗口打开时保留原应用焦点。
- 已通过完整与无默认功能的各 10 项测试、Clippy、fmt 和 desktop-file-validate。本机已安装用户级应用菜单入口与命令链接，没有设置开机自启动。


## 2026-11-27 更新：任意修饰键自动识别

- 默认及本机配置均改为 `trigger = "auto"`。Ctrl/Alt/Shift/Super 可单独触发，无需预设固定组合；按当前修饰键集合传入 prefix，再按上下文过滤条目。
- 前缀尚未显示时发生变化则重新计时；已显示时增加修饰键立即更新筛选；释放修饰键或执行实际快捷键隐藏，同一次按住期间不重开。
- 13 项测试和 Clippy 通过。FIFO 端到端验证了 Ctrl 单键过滤、Super 单键过滤、显示后添加 Shift 更新为 Ctrl+Shift、释放修饰键关闭、实际键关闭且不重开。
- 本次检查确认键盘设备已有当前用户只读 ACL；已重启真实监听，托盘显示「长按 任意修饰键 3.0 秒显示，松开即收起」，不再显示待授权状态。


## 2026-11-27 更新：1.5 秒、实时顶部组合键、同窗口更新

- 源码默认值、配置模板和本机配置的 hold_ms 均为 1500。连续按住从首个修饰键起计时，增加修饰键不重置计时。
- 面板顶部突出显示当前按住的组合键，例如 Ctrl → Ctrl + Shift。新增私有 JSON 行控制通道，筛选数据更新原 GPUI 实体，不再杀掉并重建窗口进程。
- 隐藏准备发生于长按阈值前的最后 800ms；只在阈值到达且内容尺寸、位置就绪后显示。niri 规则把初始表面设为 opacity 0，尺寸稳定后只切换一次可见性。后续更新不隐藏或重新打开窗口。
- 截图验证准备阶段所有像素 alpha 均为 0，首次可见时已是最终尺寸；两次测试首次可见约 1.57–1.59 秒。
- FIFO 端到端验证 Ctrl → Ctrl+Shift → Ctrl+Alt+Shift 的窗口 ID 和 PID 始终一致，期间没有空窗；组合键筛选和顶部文字更新正确。实际快捷键、松开已显示的 Super，以及准备期间提前释放，均正常关闭且不延迟弹出。
- 可在目标 niri 会话执行 `python3 scripts/check-live-panel.py` 复查。脚本只写入私有 FIFO，不注入真实键盘输入。
