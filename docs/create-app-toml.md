# 手动给一个应用添加快捷键

中文 · [English](create-app-toml.en.md)

以 Firefox 的“新建标签页”为例，下面三步可以把它加入 WhyNoMe 的查询窗口和长按提示。

## 1. 确认应用 ID 和文件位置

在 Linux 的 niri 桌面打开目标应用，在终端运行 `niri msg --json windows`，按窗口标题找到它，记下同一项里的 `app_id`，保留大小写。下面假设得到的是 `firefox`。

运行 `whynome init` 创建用户配置目录，再用 `whynome paths` 查看实际的 `shortcuts` 路径。在该目录下新建 `firefox.toml`，默认位置是 `~/.config/whynome/shortcuts/firefox.toml`。已有同名文件时直接编辑，保留原有条目。

Windows 查询版默认使用 `%APPDATA%\WhyNoMe\shortcuts\`。在解压目录打开 PowerShell，用 `.\whynome.exe` 运行本文命令。应用 ID 可以使用统一的程序名，例如 `firefox`。

## 2. 写入一条快捷键

```toml
schema_version = 1

[[shortcuts]]
id = "firefox.new-tab"
scope = "app:firefox"
keys = ["Ctrl+T"]
action = "新建标签页"
source = "Firefox 菜单中的快捷键提示"
```

给其他程序建文档时，把 `scope` 中的 `firefox` 换成实际的应用 ID，把按键、作用和来源换成你在该程序中确认的内容。文件名方便整理，WhyNoMe 根据 `scope` 匹配窗口。对于运行在终端里的 Vim，可用 `tool:vim` 作为作用范围。

每加一个动作，复制一次从 `[[shortcuts]]` 到 `source` 的整段，给它一个新的 `id`。推荐用“程序名.动作名”，例如 `firefox.close-tab`。所有用户文档中的 ID 都要唯一，文件开头的 `schema_version = 1` 只写一次。

- **同时按**用加号连接，例如 `["Ctrl+Shift+T"]`。
- **依次按**分成多个字符串，例如 Vim 的 `gg` 写成 `["G", "G"]`。字母键名用大写，需要 Shift 时显式写出。
- **符号键**使用键名，例如 `Super + /` 写成 `["Super+Slash"]`。更多键名见[完整格式规范](shortcut-format.md)。

## 3. 验证并查看结果

```sh
whynome validate
whynome list --app firefox --query "新建标签页"
```

第二条命令应列出包含 `Ctrl+T`、`新建标签页` 和 `app:firefox` 的一行。如果使用了其他应用 ID 或动作名，也要替换命令里的对应值。

保存后重新打开查询窗口，就能搜索新条目。要让长按提示也加载修改，从托盘退出 WhyNoMe，再启动 `whynome`。要改变按键实际执行的动作，请在目标程序自己的快捷键设置中修改绑定。
