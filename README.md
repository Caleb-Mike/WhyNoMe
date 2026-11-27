# WhyNoMe

面向 Fedora + niri + DMS 的 Rust / GPUI 快捷键助手。产品方向见 [WhyNoMe.md](WhyNoMe.md)，数据契约见 [快捷键文档规范](docs/shortcut-format.md)。

当前已实现按内容自适应尺寸的 GPUI 面板、niri 焦点应用查询、TOML 目录加载、用户覆盖与禁用、上下文和修饰键筛选。`watch` 模式被动监听 Linux 键盘：长按显示、松开或执行快捷键收起；需获得指定键盘设备读取权限。尚未安装自启动服务或实现 layer-shell 覆盖层。

## 构建与运行

本机已具备 Rust 与 Wayland 开发依赖。完整构建需要 Wayland、xkbcommon、fontconfig、Vulkan 开发库，以及 C/C++ 编译器和 pkg-config。

```sh
cargo build
cargo run -- doctor
cargo run -- init
cargo run -- validate
cargo run -- list --app kitty --prefix Ctrl+Shift
cargo run
# 自动识别当前按住的任意修饰键
cargo run -- watch
```

不带子命令默认在 DMS 状态栏常驻，不打开面板。托盘菜单支持启用／暂停、键盘读取授权和退出；重复启动只保留一个常驻实例。按住 Ctrl、Alt、Shift、Super 中任意一个或其组合达到阈值才显示对应前缀的条目，松开或完成组合键立即收起。本机已为 WhyNoMe 接入浮动窗口规则；其他机器需接入 `examples/whynome.kdl`。不安装系统服务。

```sh
# 查看实际配置路径
cargo run -- paths
# 无 GUI 环境也可校验、列出和测试目录加载
cargo test --no-default-features
cargo run --no-default-features -- list --app kitty
# 使用隔离配置目录，避免触碰个人配置
cargo run -- --config-dir /tmp/whynome-demo init
cargo run -- --config-dir /tmp/whynome-demo validate
```

## 目录

```text
assets/shortcuts/       内置 TOML（嵌入二进制）
config/config.toml     用户配置模板
src/catalog.rs         数据契约、校验、合并和筛选
src/trigger.rs         不依赖平台的长按状态机
src/panel.rs           GPUI 面板预览
src/main.rs            CLI、配置与 niri 上下文
examples/              用户快捷键文档示例
docs/                 规范与环境验证记录
```

面板按内容决定宽高，采用 18 像素正文字号，仅显示「快捷键／作用／作用目标」三列，不显示来源路径和每行附加说明。宽度上限为 820 逻辑像素、屏幕高度的 70%（最高 720）；长列表只渲染可见条目并滚动。终端内工具暂由显式配置选择。

本机验证结果见 [验证记录](docs/validation.md)。本机已应用 [niri 窗口规则](examples/whynome.kdl)，并通过 IPC 将本进程面板调整到内容尺寸和屏幕右侧；实测打开时原窗口焦点保留。此路径仍是普通浮动窗口，不是 layer-shell。

GPUI 的旧版 xattr 间接依赖有一处本地兼容修补，见 [修补说明](vendor/xattr/WHY-PATCHED.md)。

已整理本机 niri、DMS、kitty、Vim 和 Codex 的快捷键，采集范围和复用方式见 [本机扫描说明](docs/local-shortcuts.md)。完整本机清单位于 `local/shortcut-inventory.md`，该目录已被 Git 忽略。

长按监听与权限说明见 [按键交互](docs/keyboard-trigger.md)：

```sh
cargo run -- watch
```

`preview` 仅供开发调试，日常启动使用 `whynome` 或应用菜单中的 WhyNoMe。本机已安装用户级桌面启动器，不设置开机自启动。

当前顶部突出显示实时组合键；同一次长按中添加修饰键通过私有控制管道更新同一个 GPUI 窗口。首帧在尺寸与位置就绪后才显示，避免先拉满再缩小。
