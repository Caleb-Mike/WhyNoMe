# 快捷键文档规范 v1

本规范是 WhyNoMe 的输入契约。快捷键条目用于展示，不会注册或执行组合键，也不修改应用绑定。

## 固定位置

| 内容 | 项目内位置 | 运行时位置 |
| --- | --- | --- |
| 内置快捷键 | `assets/shortcuts/*.toml` | 编译时嵌入二进制，无需依赖当前工作目录 |
| 应用配置模板 | `config/config.toml` | `$XDG_CONFIG_HOME/whynome/config.toml` |
| 用户快捷键 | 不提交私人配置 | `$XDG_CONFIG_HOME/whynome/shortcuts/*.toml` |

`XDG_CONFIG_HOME` 未设置或为空时使用 `~/.config`；设置时必须为绝对路径。
`--config-dir PATH` 优先于 XDG 规则，PATH 本身就是包含 `config.toml` 与 `shortcuts/` 的配置根目录。
`whynome paths` 输出实际路径；`whynome init` 创建目录和配置，不覆盖已有配置，也不复制内置条目。

只读取 `shortcuts/` 的直接子文件，扩展名必须为小写 `.toml`，不递归读取。建议每个来源一个文件，如 `niri.toml`、`dms.toml`、`kitty.toml`、`tmux.toml`、`neovim.toml`、`codex.toml`。文件名只便于整理，匹配行为由条目字段决定。

## 完整示例

```toml
schema_version = 1

[[shortcuts]]
id = "kitty.copy"
scope = "app:kitty"
keys = ["Ctrl+Shift+C"]
action = "复制选区"
source = "~/.config/kitty/kitty.conf"
enabled = true

[[shortcuts]]
id = "tmux.split-horizontal"
scope = "tool:tmux"
keys = ["Ctrl+B", "Shift+5"]
action = "左右分屏（默认 tmux 前缀）"
source = "~/.tmux.conf"
```

`keys` 的每个元素表示同时按下的一组键，数组表示依次按下的序列。例如 `['Ctrl+B', 'C']` 表示先按 Ctrl+B，再按 C；不是同时按三个键。

| 字段 | 类型 | 约束 |
| --- | --- | --- |
| `schema_version` | 整数 | 文档必填，目前仅接受 `1` |
| `shortcuts` | 表数组 | 必填，允许 `[]` |
| `id` | 字符串 | 条目必填；非空，只含小写 ASCII 字母、数字、`.`、`-`、`_`；建议 `来源.动作`，发布后保持稳定 |
| `scope` | 字符串 | `desktop`、`app:<app_id>` 或 `tool:<工具名>`，后缀非空且不含空白 |
| `keys` | 字符串数组 | 非空；每一段必须包含恰好一个普通键，修饰键可为零或多个 |
| `action` | 字符串 | 非空，面向用户的简短动作说明 |
| `source` | 字符串 | 非空，绑定来源或配置路径；用于 CLI 与清单审计，面板不展示，不自动读取此路径 |
| `enabled` | 布尔值 | 可选，默认 `true`；`false` 用于禁用某个 ID |

未知字段、未知版本、重复 ID、非法键名都视为错误，不静默忽略。出错时命令退出失败，并指出文档或条目。禁用条目仍须提供完整字段，以保证每份文档都可独立校验。

## 按键表示

大小写敏感。修饰键只接受 `Ctrl`、`Shift`、`Alt`、`Super`，不接受 `Control`、`Mod`、左右修饰键别名。

普通键接受：

- 单个 ASCII 大写字母 `A`–`Z`、数字 `0`–`9`。
- `F1`–`F24`。
- `Enter`、`Escape`、`Tab`、`Space`、`Backspace`、`Delete`、`Insert`、`Home`、`End`、`PageUp`、`PageDown`、`Left`、`Right`、`Up`、`Down`。
- `Plus`、`Minus`、`Comma`、`Period`、`Slash`、`Backslash`、`Semicolon`、`Apostrophe`、`Grave`、`BracketLeft`、`BracketRight`、`Equal`。

本地扫描新增支持的规范键名：

- `Print`、`Menu`、`KpAdd`、`KpSubtract`。
- 符号键名 `Question`、`Dollar`、`ParenLeft`、`ParenRight`、`BraceLeft`、`BraceRight`、`DoubleQuote`、`At`、`Exclamation`、`Colon`、`Less`、`Greater`、`Percent`、`Ampersand`、`Asterisk`、`Caret`、`Underscore`、`Pipe`、`Tilde`、`Hash`。这些保留来源中的符号键语义，不自动转换为某种布局的 Shift+数字。
- 媒体键 `XF86AudioRaiseVolume`、`XF86AudioLowerVolume`、`XF86AudioMute`、`XF86AudioMicMute`、`XF86AudioPlay`、`XF86AudioStop`、`XF86AudioPrev`、`XF86AudioNext`。
- 亮度键 `XF86MonBrightnessUp`、`XF86MonBrightnessDown`、`XF86KbdBrightnessUp`、`XF86KbdBrightnessDown`。
- 指针滚动输入 `WheelScrollUp`、`WheelScrollDown`、`WheelScrollLeft`、`WheelScrollRight`、`TouchpadScrollUp`、`TouchpadScrollDown`、`TouchpadScrollLeft`、`TouchpadScrollRight`，用于记录带修饰键的 niri 滚动绑定，不能当作键盘按键触发。

`+` 是分隔符，加号键写为 `Plus`。修饰键顺序不影响匹配，建议按 `Ctrl+Alt+Shift+Super` 排列。字母大写代表键名，并不隐含 Shift；Shift 必须显式写出。v1 不自动推导键盘布局或符号对应的 Shift 组合，按真实绑定的普通键与修饰键记录，例如常见布局中的 `%` 可表示为 `Shift+5`。

前缀筛选只允许修饰键，例如 `--prefix Ctrl+Shift`。匹配第一段中包含这些修饰键的条目，允许条目包含额外修饰键；无前缀则显示全部。后续段完整展示，v1 尚不跟踪序列输入进度。

## 上下文与合并

1. 加载嵌入的内置目录，再加载用户目录。用户文件按文件名排序读取。
2. 用户条目与内置条目 ID 相同时，整条替换，不按字段合并；设 `enabled = false` 则隐藏。用户目录内的重复 ID 一律报错，避免依赖文件覆盖顺序。
3. 不同 ID 即使组合键相同也保留，面板显示各自来源，不推断冲突优先级。
4. `desktop` 总是适用。`app:<app_id>` 精确匹配 niri 返回的应用 ID（区分大小写），不根据窗口标题猜测。
5. `tool:<name>` 由 `--tool name` 显式追加；配置中的 `terminal_tools` 仅在已知终端应用 kitty、Ghostty、Alacritty、foot 下追加。它代表用户手动选定的工具组，不代表自动识别到正在运行的工具。
6. niri 不可用或无焦点窗口时保留桌面条目；没有适用条目则显示空态。每次启动重新加载，v1 不热重载。

内置 kitty 条目是上游默认值，明确标注可能被本机覆盖。niri、DMS 的绑定由用户配置决定，首版不编造通用绑定；请依据自己的配置录入。

## 应用配置 v1

```toml
schema_version = 1
hold_ms = 1500
trigger = "auto"
terminal_tools = []
```

`hold_ms` 为 100–30000 毫秒。默认启动进入托盘常驻，达到此阈值才显示面板。`trigger` 默认 `"auto"`，自动根据当前按住的 Ctrl/Alt/Shift/Super 及组合触发，并以该组修饰键筛选条目；无需指定固定触发键。显式固定提示键配置仍兼容。这两项用于常驻键盘监听，缺少读取权限时托盘会提示授权；开发用 preview 不监听全局键盘。`terminal_tools` 为无空白的非空工具名数组，例如 `['tmux', 'neovim']`。未知字段报错。

提交快捷键变更前运行 `cargo run -- validate`；检查指定用户目录可用 `cargo run -- --config-dir /path/to/config validate`。
