mod catalog;
#[cfg(all(target_os = "linux", any(feature = "gui", test)))]
mod key_capture;
#[cfg(target_os = "linux")]
mod keyboard;
#[cfg(all(feature = "gui", target_os = "linux"))]
mod panel;
#[cfg(target_os = "linux")]
mod panel_data;
mod presentation;
#[cfg(target_os = "linux")]
mod resident;
mod search;
#[cfg(all(feature = "gui", target_os = "linux"))]
mod search_window;
#[cfg(all(feature = "gui", target_os = "linux"))]
mod shortcuts_inhibit;
#[cfg(all(feature = "gui", target_os = "linux"))]
mod text_input;
#[cfg(target_os = "linux")]
mod trigger;
#[cfg(windows)]
mod windows_search;
use anyhow::{Context, Result, ensure};
use clap::{Parser, Subcommand};
use serde::Deserialize;
#[cfg(not(windows))]
use std::process::Command;
use std::{env, fs, path::PathBuf};

#[derive(Parser)]
#[command(version, about = "WhyNoMe 快捷键助手")]
struct Args {
    /// 配置根目录，包含 config.toml 和 shortcuts/
    #[arg(long, global = true)]
    config_dir: Option<PathBuf>,
    #[command(subcommand)]
    command: Option<Action>,
}
#[derive(Subcommand)]
enum Action {
    /// 校验配置和所有快捷键文档
    Validate,
    /// 常驻：长按显示，松开触发键或按实际快捷键收起
    Watch {
        #[arg(long)]
        trigger: Option<String>,
        /// 指定键盘设备，可重复；默认发现键盘设备
        #[arg(long)]
        device: Vec<PathBuf>,
    },
    /// 输出解析后的配置路径
    Paths,
    /// 输出匹配的快捷键（不打开窗口）
    List(Filter),
    /// 打开快捷键查询主界面，可按应用、功能或组合键搜索
    Search {
        query: Vec<String>,
        /// 直接进入按键录入
        #[arg(long)]
        record: bool,
        /// 打开查询窗口，再次调用时收起
        #[arg(long, conflicts_with_all = ["record", "query"])]
        toggle: bool,
    },
    /// 开发用面板预览
    #[command(hide = true)]
    Preview(Filter),
    /// Internal live panel controlled by the resident process.
    #[command(hide = true)]
    PanelWorker,
    /// 初始化用户配置（保留已有文件）
    Init,
    /// 查询 niri 焦点窗口和运行环境
    Doctor,
}
#[derive(Clone, Default, clap::Args)]
pub struct Filter {
    /// 按应用、功能和组合键搜索
    #[arg(long)]
    query: Option<String>,
    /// 手动应用 ID；缺省从 niri 读取
    #[arg(long)]
    app: Option<String>,
    /// 修饰键前缀，例如 Ctrl+Shift
    #[arg(long)]
    prefix: Option<String>,
    /// 手动追加终端工具，可重复指定
    #[arg(long)]
    tool: Vec<String>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Config {
    schema_version: u32,
    #[serde(default = "default_hold_ms")]
    hold_ms: u64,
    #[serde(default = "default_trigger")]
    trigger: String,
    #[serde(default)]
    terminal_tools: Vec<String>,
}
fn default_hold_ms() -> u64 {
    1000
}
fn default_trigger() -> String {
    "auto".into()
}
impl Default for Config {
    fn default() -> Self {
        Self {
            schema_version: 1,
            hold_ms: 1000,
            trigger: "auto".into(),
            terminal_tools: vec![],
        }
    }
}
fn config_root(explicit: Option<PathBuf>) -> Result<PathBuf> {
    if let Some(path) = explicit {
        return Ok(path);
    }
    #[cfg(windows)]
    {
        return Ok(
            PathBuf::from(env::var_os("APPDATA").context("APPDATA is unset")?).join("WhyNoMe"),
        );
    }
    #[cfg(not(windows))]
    {
        if let Some(path) = env::var_os("XDG_CONFIG_HOME").filter(|p| !p.is_empty()) {
            let path = PathBuf::from(path);
            ensure!(path.is_absolute(), "XDG_CONFIG_HOME must be absolute");
            return Ok(path.join("whynome"));
        }
        Ok(
            PathBuf::from(env::var_os("HOME").context("HOME is unset; use --config-dir")?)
                .join(".config/whynome"),
        )
    }
}
#[cfg(windows)]
fn focused_app() -> Result<Option<String>> {
    Ok(None)
}
#[cfg(not(windows))]
fn focused_app() -> Result<Option<String>> {
    let output = Command::new("niri")
        .args(["msg", "--json", "focused-window"])
        .output()
        .context("cannot execute niri")?;
    ensure!(
        output.status.success(),
        "niri IPC failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let window: serde_json::Value = serde_json::from_slice(&output.stdout)?;
    Ok(window
        .get("app_id")
        .and_then(|v| v.as_str())
        .map(str::to_owned))
}
fn main() -> Result<()> {
    let args = Args::parse();
    let root = config_root(args.config_dir)?;
    #[cfg(windows)]
    let action = args.command.unwrap_or(Action::Search {
        query: vec![],
        record: false,
        toggle: false,
    });
    #[cfg(not(windows))]
    let action = args.command.unwrap_or(Action::Watch {
        trigger: None,
        device: vec![],
    });
    if matches!(action, Action::PanelWorker) {
        #[cfg(all(feature = "gui", target_os = "linux"))]
        return panel::run_worker();
        #[cfg(not(all(feature = "gui", target_os = "linux")))]
        anyhow::bail!("panel-worker requires the gui feature");
    }
    match action {
        Action::Paths => {
            println!(
                "config: {}\nshortcuts: {}\nbuilt-ins: embedded in executable",
                root.join("config.toml").display(),
                root.join("shortcuts").display()
            );
            return Ok(());
        }
        Action::Init => {
            fs::create_dir_all(root.join("shortcuts"))?;
            use std::io::Write;
            let path = root.join("config.toml");
            match fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&path)
            {
                Ok(mut file) => file.write_all(include_bytes!("../config/config.toml"))?,
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
                Err(e) => return Err(e.into()),
            }
            println!("配置目录已就绪：{}", root.display());
            return Ok(());
        }
        Action::Doctor => {
            #[cfg(windows)]
            println!("Windows x64 search edition");
            #[cfg(not(windows))]
            println!(
                "Wayland: {:?}\nniri socket: {:?}\nFocused app: {:?}",
                env::var_os("WAYLAND_DISPLAY"),
                env::var_os("NIRI_SOCKET"),
                focused_app()?
            );
            return Ok(());
        }
        _ => {}
    }
    let path = root.join("config.toml");
    let config: Config = if path.exists() {
        toml::from_str(&fs::read_to_string(&path)?)
            .with_context(|| format!("invalid {}", path.display()))?
    } else {
        Config::default()
    };
    ensure!(
        config.schema_version == 1,
        "unsupported config schema_version"
    );
    ensure!(
        (100..=30000).contains(&config.hold_ms),
        "hold_ms must be 100..30000"
    );
    if config.trigger != "auto" {
        catalog::chord(&config.trigger, false)
            .or_else(|_| catalog::chord(&config.trigger, true))
            .context("invalid trigger")?;
    }
    ensure!(
        config
            .terminal_tools
            .iter()
            .all(|s| !s.is_empty() && !s.chars().any(char::is_whitespace)),
        "invalid terminal_tools"
    );
    let catalog = catalog::Catalog::load(&root.join("shortcuts"))?;
    if matches!(action, Action::Validate) {
        println!("OK: {} shortcut records; {}", catalog.len(), root.display());
        return Ok(());
    }
    if let Action::Search {
        query,
        record,
        toggle,
    } = &action
    {
        #[cfg(windows)]
        return windows_search::run(catalog, &query.join(" "), *record, *toggle);
        #[cfg(all(feature = "gui", target_os = "linux"))]
        return search_window::run(
            &root,
            catalog,
            (!query.is_empty()).then(|| query.join(" ")),
            *record,
            *toggle,
        );
        #[cfg(not(any(windows, all(feature = "gui", target_os = "linux"))))]
        {
            let _ = (query, record, toggle);
            anyhow::bail!("search requires the gui feature");
        }
    }
    #[cfg(not(target_os = "linux"))]
    if matches!(action, Action::Watch { .. }) {
        anyhow::bail!("Global hold hints currently require Linux");
    }
    #[cfg(target_os = "linux")]
    if let Action::Watch { trigger, device } = action {
        let Some(_instance) = resident::lock(&root)? else {
            return Ok(());
        };
        return keyboard::watch(
            keyboard::Trigger::parse(trigger.as_deref().unwrap_or(&config.trigger))?,
            std::time::Duration::from_millis(config.hold_ms),
            device,
            catalog,
            config.terminal_tools,
            &root,
        );
    }
    let preview = matches!(action, Action::Preview(_));
    let filter = match action {
        Action::List(f) | Action::Preview(f) => f,
        _ => unreachable!(),
    };
    let app = if let Some(app) = filter.app {
        Some(app)
    } else {
        match focused_app() {
            Ok(app) => app,
            Err(e) => {
                eprintln!("上下文不可用：{e:#}；仅显示桌面条目");
                None
            }
        }
    };
    let mut scopes = vec![];
    if let Some(app) = &app {
        scopes.push(format!("app:{app}"));
    }
    let mut tools = filter.tool;
    if app
        .as_deref()
        .is_some_and(|s| matches!(s, "kitty" | "com.mitchellh.ghostty" | "Alacritty" | "foot"))
    {
        tools.extend(config.terminal_tools);
    }
    scopes.extend(tools.into_iter().map(|s| format!("tool:{s}")));
    let prefix = filter
        .prefix
        .as_deref()
        .map(|p| catalog::chord(p, true))
        .transpose()?
        .unwrap_or_default();
    let entries: Vec<_> = catalog
        .select(&scopes, &prefix)
        .into_iter()
        .filter(|entry| search::matches(entry, filter.query.as_deref().unwrap_or("")))
        .collect();
    if preview {
        #[cfg(all(feature = "gui", target_os = "linux"))]
        panel::run(
            entries,
            app.unwrap_or_else(|| "desktop".into()),
            filter.prefix.unwrap_or_else(|| "全部按键".into()),
        )?;
        #[cfg(not(all(feature = "gui", target_os = "linux")))]
        anyhow::bail!("preview requires the gui feature; run cargo build");
    } else {
        for entry in entries {
            println!(
                "{}\t{}\t{}\t{}",
                entry.keys.join(" → "),
                entry.action,
                entry.scope,
                entry.source
            );
        }
    }
    Ok(())
}
