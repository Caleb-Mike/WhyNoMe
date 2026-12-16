# WhyNoMe 安装与打包 / Installation and packaging

| 平台 / Platform | 包内功能 / Included features |
| --- | --- |
| Linux x86_64 · Fedora 44 + niri/Wayland | 托盘、1 秒长按提示、查询、按键录入 / Tray, hold hints, search and key recording |
| Windows x64 · 查询版 / Search edition | 原生窗口、按应用、功能或组合键文本查询、TOML 配置和 CLI / Native search window, text queries by app, action or chord, TOML files and CLI |
| macOS | 尚无已验证的安装包 / No verified package yet |

**Linux** — 解压后运行 `./whynome search` 打开查询，或运行 `./whynome` 启动托盘。将程序加入 PATH，并按需将包内 `whynome.kdl` 加入 niri 配置，可启用 Super+/。需要 Wayland、libxkbcommon 及可用的 Vulkan 图形环境。

Extract the archive and run `./whynome search` for the search window or `./whynome` for the tray. Add the executable to PATH and include the supplied niri configuration to enable Super+/. The Linux binary targets Fedora 44 x86_64 with Wayland, libxkbcommon and working Vulkan graphics.

**Windows** — 解压 ZIP 后双击 `whynome.exe`。在搜索框输入应用、功能或按键名称，例如 `kitty Ctrl+Shift+T`。首次添加文档时，在解压目录的 PowerShell 中运行 `.\whynome.exe init`。Windows 查询版尚未移植 Linux 的全局长按、托盘、Super+/ 和按键录入功能。

Extract the ZIP and double-click `whynome.exe`. Type an app, action or chord in the search box. Run `.\whynome.exe init` from PowerShell to create your shortcuts folder. Global hold hints, tray integration, Super+/ and physical key recording are currently Linux features.

快捷键文档入门 / Write a shortcut file: see `docs/create-app-toml.md` (中文) or `docs/create-app-toml.en.md` (English) in the archive or repository.

## 从源码打包 / Package from source

在仓库根目录运行与平台对应的命令。Run from the repo root on the target OS with Rust and Python 3.11+.

Linux:
```sh
cargo build --release --locked
python3 scripts/package.py linux target/release/whynome
```

Windows (PowerShell):
```powershell
cargo build --release --locked --no-default-features
python scripts/package.py windows target/release/whynome.exe
```

产物保存在 `target/dist/`。Packages are written to `target/dist/`.
