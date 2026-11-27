# 本机快捷键扫描

2026-11-26 已生成本机完整清单：`local/shortcut-inventory.md`。本机文件不进入 Git；原始结构化快照位于 `local/raw/`，可加载的 TOML 位于 `local/shortcuts/`，并已安装到 WhyNoMe 用户配置目录。

## 来源

| 应用 | 采集方式 | 本次结果 |
| --- | --- | --- |
| niri 26.04 | `dms keybinds show niri`，另与主配置和 DMS include 的有效绑定逐项交叉核对 | 133 条全局绑定，其中 1 条 DMS 启动器入口分入 dms.toml |
| DMS 1.4.4 | 本机启动器、剪贴板、通知中心和文件浏览器 QML 按键处理器；读取相关设置值 | 1 条全局入口与 85 条面板内按键；按面板区分 tool scope |
| kitty 0.47.1 | 使用 `kitty +runpy` 调用本机 `kitty.config.load_config`，读取最终 keyboard_modes 的 keymap | 79 条，包括多段序列和替代键 |
| Vim 9.2 | `vim -u ~/.vimrc -i NONE -n -es` 加载配置和插件后读取 maplist()/getscriptinfo()；另触发 User lsp_buffer_enabled 读取条件映射 | 13 条普通启动映射、9 条 LSP 条件映射，另附 46 条内置常用命令参考 |
| Codex CLI 0.172.0 | 只浏览独立本机交互进程的 `?` 与 `/keymap` 页面，不发送模型请求、不编辑键位 | 全部 159 个可配置动作，6 个未绑定；153 个已绑定动作展开替代键后为 228 条，另有 8 条提示 |

合计 601 条 TOML 记录；同一动作的替代键各为一条记录，序列则保留在同一条 keys 数组中。扫描关注用户绑定和主要工作界面，不声称穷举 Vim 的全部原生命令、文件类型插件映射、netrw 局部映射或所有 DMS 控件。

## 再次整理已采集的快照

```sh
python3 scripts/export-shortcut-snapshot.py
cargo run -- --config-dir local validate
```

导出脚本是快照转换器，不是自动重新采集程序。尤其 Codex 版本更新后需要重新读取本机 `/keymap`，不能仅套用旧版默认值。快照中的源文件 SHA-256 与版本保存在 `local/raw/manifest.json`；不要把过期快照视为实时配置。

当前导出的终端工具组需显式选择：

```sh
cargo run -- list --app kitty --tool vim
cargo run -- list --app kitty --tool codex
cargo run -- list --app kitty --tool dms-launcher
```

DMS 面板内条目按 `tool:dms-launcher`、`tool:dms-clipboard`、`tool:dms-notifications`、`tool:dms-files` 区分。v1 未自动检测面板或 Vim 模式，适用条件直接写入动作说明。扫描和导入均没有修改源应用的快捷键配置。
