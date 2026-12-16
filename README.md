# WhyNoMe

面向 Fedora + niri + DMS 的 Rust / GPUI 快捷键助手。产品方向见 [WhyNoMe.md](WhyNoMe.md)，数据契约见 [快捷键文档规范](docs/shortcut-format.md)。
快捷键文档入门：[中文](docs/create-app-toml.md) · [English](docs/create-app-toml.en.md)。

安装与打包 / Install and package：[中文与英文说明](packaging/INSTALL.md)。

当前已实现按内容自适应尺寸的 GPUI 面板、niri 焦点应用查询、TOML 目录加载、用户覆盖与禁用、上下文和修饰键筛选。`watch` 模式被动监听 Linux 键盘：长按显示、松开或执行快捷键收起；默认长按 1 秒显示；支持一次授权全部键盘，包括以后新接入的键盘。尚未安装自启动服务或实现 layer-shell 覆盖层。

## 构建与运行

本机已具备 Rust 与 Wayland 开发依赖。完整构建需要 Wayland、xkbcommon、fontconfig、Vulkan 开发库，以及 C/C++ 编译器和 pkg-config。

```sh
cargo build
cargo run -- doctor
cargo run -- init
cargo run -- validate
cargo run -- list --app kitty --prefix Ctrl+Shift
# 打开查询主界面：输入应用、作用或组合键
cargo run -- search
cargo run -- search kitty 新建标签页
cargo run
# 自动识别当前按住的任意修饰键
cargo run -- watch
```

不带子命令默认在 DMS 状态栏常驻，不打开面板。左键托盘图标打开查询主界面；右键菜单支持查询、启用／暂停、一次授权所有键盘和退出；重复启动只保留一个常驻实例。按住 Ctrl、Alt、Shift、Super 中任意一个或其组合达到阈值才显示对应前缀的条目，松开或完成组合键立即收起。本机已为 WhyNoMe 接入浮动窗口规则；其他机器需接入 `examples/whynome.kdl`。不安装系统服务。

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

支持多键盘与热插拔；托盘「一次授权所有键盘（含以后接入）…」通过一次系统认证安装会话权限规则，当前和以后接入的键盘自动监听。「键盘」子菜单保留逐设备状态及临时授权入口。

查询主界面加载全部已启用条目，不受当前焦点应用限制。支持输入 `kitty 新建标签页` 按功能查键，也支持 `Ctrl+Shift+T` 按键查作用；忽略组合键大小写、顺序及加号周围空格。应用筛选和关键词共同生效，点击快捷键可复制。重复打开聚焦同一查询窗口，关闭查询窗口后常驻托盘继续运行。也可使用 `whynome list --app kitty --query "新建标签页"` 查询文本。


本机已设置 **Super + /** 显示或收起查询主界面，绑定随 `examples/whynome.kdl` 提供。其他机器可自行改键，并把 `examples/shortcuts/whynome.toml` 放入用户快捷键目录，使速查面板也能显示这个入口。

按键反查优先使用搜索框旁的 **按键录入**：直接按 Ctrl、Shift 等修饰键或完整组合，实时查找包含这些按键的条目，松开后保留结果。它只匹配实际按键字段，不会把作用文字中的字母当作快捷键。应用筛选、文字搜索与录入按键共同生效；「清除按键」只清除按键条件，「清空」清除文字和按键。Esc 或「完成录入」结束录入，结果保留。也可运行 `whynome search --record` 直接进入录入。

录入时通过 Wayland keyboard-shortcuts-inhibit 暂时接管桌面快捷键，结束或关闭时释放；窗口失焦时由桌面停用接管。niri 中显式 `allow-inhibiting=false` 的保留键仍由桌面处理（本机为 Super+Escape）。桌面不支持此协议时会在录入状态提示。主界面有焦点时不会触发另一层长按提示面板。
