use crate::{catalog::Shortcut, panel_data::PanelData};
use anyhow::Context as _;
use gpui::{
    App, Application, Bounds, Context, Window, WindowBounds, WindowOptions, div, prelude::*, px,
    rgb, size,
};
use std::{
    io::BufRead,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    time::Duration,
};

const CHROME_HEIGHT: f32 = 100.;
const ROW_GAP: f32 = 5.;
const FONT_SIZE: f32 = 18.;

struct DisplayRow {
    keys: String,
    action: String,
    target: String,
}
struct Panel {
    rows: Vec<DisplayRow>,
    app: String,
    prefix: String,
    key_width: f32,
    target_width: f32,
    row_height: f32,
    list_height: f32,
}
fn text_width(text: &str, font_size: f32) -> f32 {
    text.lines()
        .map(|line| unicode_width::UnicodeWidthStr::width(line) as f32 * font_size * 0.56)
        .fold(0., f32::max)
}
fn display_row(s: Shortcut) -> DisplayRow {
    let (mode, action) = if s.action.starts_with('[') {
        s.action
            .split_once(']')
            .map(|(m, a)| (m.trim_start_matches('['), a.trim()))
            .unwrap_or(("", s.action.as_str()))
    } else {
        ("", s.action.as_str())
    };
    // Snapshot imports retain original action names for auditing; the panel
    // shows just the translated action, never the source path or audit suffix.
    let action = action
        .rsplit_once('（')
        .filter(|(_, suffix)| suffix.ends_with('）') && suffix.trim_end_matches('）').is_ascii())
        .map(|(main, _)| main)
        .unwrap_or(action)
        .to_owned();
    let target = match s.scope.as_str() {
        "desktop" if s.id.contains("dms") => "DMS".to_owned(),
        "desktop" => "niri".to_owned(),
        "app:kitty" => "Kitty".to_owned(),
        "tool:vim" => format!(
            "Vim{}",
            if mode.is_empty() {
                String::new()
            } else {
                format!(" · {}", mode.replace("内置常用／", ""))
            }
        ),
        "tool:codex" => format!(
            "Codex{}",
            match mode {
                "Vim normal" => " · 普通模式",
                "Vim operator" => " · 操作模式",
                "Vim text object" => " · 文本对象",
                "Vim search" => " · 搜索模式",
                "Pager" => " · 对话记录",
                "List" => " · 列表",
                "Agents" => " · 任务",
                "Approval" => " · 审批",
                _ => "",
            }
        ),
        "tool:dms-launcher" => "DMS · 启动器".into(),
        "tool:dms-clipboard" => "DMS · 剪贴板".into(),
        "tool:dms-notifications" => "DMS · 通知".into(),
        "tool:dms-files" => "DMS · 文件".into(),
        other => other
            .strip_prefix("app:")
            .or_else(|| other.strip_prefix("tool:"))
            .unwrap_or(other)
            .to_owned(),
    };
    DisplayRow {
        keys: s.keys.join(" → "),
        action,
        target,
    }
}
impl Panel {
    fn fit(
        entries: Vec<Shortcut>,
        app: String,
        prefix: String,
        screen: (f32, f32),
    ) -> (Self, gpui::Size<gpui::Pixels>) {
        let rows: Vec<_> = entries.into_iter().map(display_row).collect();
        let max_width = 820_f32.min((screen.0 - 48.).max(300.));
        let key_width = rows
            .iter()
            .map(|r| text_width(&r.keys, FONT_SIZE))
            .fold(150., f32::max)
            .min(max_width * 0.32);
        let target_width = rows
            .iter()
            .map(|r| text_width(&r.target, FONT_SIZE))
            .fold(90., f32::max)
            .min(max_width * 0.24);
        let action_width = rows
            .iter()
            .map(|r| text_width(&r.action, FONT_SIZE))
            .fold(180., f32::max);
        let width = (key_width + target_width + action_width + 72.)
            .max(480_f32.min(max_width))
            .min(max_width)
            .ceil();
        let action_space = (width - key_width - target_width - 72.).max(1.);
        let row_height = rows
            .iter()
            .map(|r| {
                let lines = (text_width(&r.action, FONT_SIZE) / action_space)
                    .ceil()
                    .clamp(1., 2.)
                    .max(
                        (text_width(&r.keys, FONT_SIZE) / key_width)
                            .ceil()
                            .clamp(1., 2.),
                    );
                lines * 26. + 16.
            })
            .fold(42., f32::max);
        let content = if rows.is_empty() {
            42.
        } else {
            rows.len() as f32 * (row_height + ROW_GAP) - ROW_GAP
        };
        let max_height = 720_f32.min(screen.1 * 0.7).max(CHROME_HEIGHT + 42.);
        let list_height = content.min(max_height - CHROME_HEIGHT).ceil();
        let bounds = size(px(width), px(CHROME_HEIGHT + list_height));
        (
            Self {
                rows,
                app,
                prefix,
                key_width,
                target_width,
                row_height,
                list_height,
            },
            bounds,
        )
    }
    fn row(&self, ix: usize) -> gpui::Div {
        let r = &self.rows[ix];
        div()
            .h(px(self.row_height + ROW_GAP))
            .pb(px(ROW_GAP))
            .child(
                div()
                    .h(px(self.row_height))
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .p(px(8.))
                    .rounded_md()
                    .bg(rgb(0x202738))
                    .child(
                        div()
                            .w(px(self.key_width))
                            .flex_shrink_0()
                            .line_clamp(2)
                            .text_color(rgb(0x9fd8cf))
                            .child(r.keys.clone()),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .line_clamp(2)
                            .child(r.action.clone()),
                    )
                    .child(
                        div()
                            .w(px(self.target_width))
                            .flex_shrink_0()
                            .truncate()
                            .text_color(rgb(0xb9c5d9))
                            .child(r.target.clone()),
                    ),
            )
    }
}
impl Render for Panel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let list = if self.rows.is_empty() {
            div()
                .h(px(self.list_height))
                .py_2()
                .child("当前没有匹配的快捷键")
                .into_any_element()
        } else {
            gpui::uniform_list(
                "shortcuts",
                self.rows.len(),
                cx.processor(|this, range: std::ops::Range<usize>, _, _| {
                    range.map(|ix| this.row(ix)).collect::<Vec<_>>()
                }),
            )
            .h(px(self.list_height))
            .w_full()
            .flex_shrink_0()
            .into_any_element()
        };
        div()
            .size_full()
            .bg(rgb(0x151923))
            .text_color(rgb(0xe9edf5))
            .font_family("sans-serif")
            .text_size(px(FONT_SIZE))
            .line_height(px(26.))
            .p(px(16.))
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(
                div()
                    .h(px(32.))
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_3()
                    .child(
                        div()
                            .text_size(px(24.))
                            .text_color(rgb(0x9fd8cf))
                            .child(self.prefix.replace('+', " + ")),
                    )
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .text_size(px(15.))
                            .text_color(rgb(0x95a5bd))
                            .child(self.app.clone()),
                    ),
            )
            .child(
                div()
                    .h(px(20.))
                    .flex_shrink_0()
                    .flex()
                    .gap(px(12.))
                    .px(px(8.))
                    .text_size(px(15.))
                    .line_height(px(20.))
                    .text_color(rgb(0x95a5bd))
                    .child(div().w(px(self.key_width)).flex_shrink_0().child("快捷键"))
                    .child(div().flex_1().child("作用"))
                    .child(
                        div()
                            .w(px(self.target_width))
                            .flex_shrink_0()
                            .child("作用目标"),
                    ),
            )
            .child(list)
    }
}

fn screen_size(cx: &App) -> (f32, f32) {
    // niri knows the current output even before this window is mapped.
    let focused = std::process::Command::new("niri")
        .args(["msg", "--json", "focused-output"])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .and_then(|o| serde_json::from_slice::<serde_json::Value>(&o.stdout).ok())
        .and_then(|v| {
            Some((
                v["logical"]["width"].as_f64()? as f32,
                v["logical"]["height"].as_f64()? as f32,
            ))
        });
    focused
        .or_else(|| {
            cx.primary_display().map(|d| {
                (
                    f32::from(d.bounds().size.width),
                    f32::from(d.bounds().size.height),
                )
            })
        })
        .unwrap_or((1280., 800.))
}

// A mapped niri surface starts at opacity 0 (see the app-specific rule).
// Keep it hidden while initial configure/resize animations settle. Subsequent
// updates resize this same surface; visibility is enabled exactly once.
fn niri_geometry(
    initial: gpui::Size<gpui::Pixels>,
    screen: (f32, f32),
    rx: mpsc::Receiver<gpui::Size<gpui::Pixels>>,
    wanted: Arc<AtomicBool>,
) -> Arc<AtomicBool> {
    let ready = Arc::new(AtomicBool::new(std::env::var_os("NIRI_SOCKET").is_none()));
    if ready.load(Ordering::Acquire) {
        return ready;
    }
    let visible = ready.clone();
    std::thread::spawn(move || {
        use std::{process::Command, time::Instant};
        let mut desired = initial;
        let mut applied = None;
        let mut window_id = None;
        let mut changed = Instant::now();
        loop {
            for update in rx.try_iter() {
                desired = update;
            }
            if visible.load(Ordering::Acquire) && applied == Some(desired) {
                match rx.recv() {
                    Ok(update) => {
                        desired = update;
                        continue;
                    }
                    Err(_) => return,
                }
            }
            let windows = Command::new("niri")
                .args(["msg", "--json", "windows"])
                .output()
                .ok()
                .filter(|o| o.status.success())
                .and_then(|o| serde_json::from_slice::<Vec<serde_json::Value>>(&o.stdout).ok());
            let own = windows.and_then(|windows| {
                windows.into_iter().find(|w| {
                    w["pid"].as_u64() == Some(u64::from(std::process::id()))
                        && w["app_id"] == "io.whynome.WhyNoMe"
                })
            });
            if let Some(own) = own {
                let Some(id) = own["id"].as_u64() else {
                    return;
                };
                window_id = Some(id);
                let id = id.to_string();
                if applied != Some(desired) {
                    let width = f32::from(desired.width).ceil().to_string();
                    let height = f32::from(desired.height).ceil().to_string();
                    let x = (screen.0 - f32::from(desired.width) - 24.)
                        .max(0.)
                        .round()
                        .to_string();
                    let mut commands = vec![];
                    if own["is_floating"] != true {
                        commands.push(vec!["move-window-to-floating", "--id", &id]);
                    }
                    commands.extend([
                        vec!["set-window-width", "--id", &id, &width],
                        vec!["set-window-height", "--id", &id, &height],
                        vec!["move-floating-window", "--id", &id, "--x", &x, "--y", "16"],
                    ]);
                    for args in commands {
                        match Command::new("niri")
                            .args(["msg", "action"])
                            .args(args)
                            .output()
                        {
                            Ok(o) if o.status.success() => {}
                            _ => {
                                eprintln!("WhyNoMe 窗口尺寸设置失败");
                                return;
                            }
                        }
                    }
                    applied = Some(desired);
                    changed = Instant::now();
                } else if !visible.load(Ordering::Acquire)
                    && changed.elapsed() >= Duration::from_millis(140)
                {
                    let size = &own["layout"]["window_size"];
                    if wanted.load(Ordering::Acquire)
                        && size[0].as_f64() == Some(f32::from(desired.width) as f64)
                        && size[1].as_f64() == Some(f32::from(desired.height) as f64)
                        && Command::new("niri")
                            .args(["msg", "action", "toggle-window-rule-opacity", "--id", &id])
                            .output()
                            .is_ok_and(|o| o.status.success())
                    {
                        visible.store(true, Ordering::Release);
                    }
                }
            } else if window_id.is_some() {
                return;
            }
            match rx.recv_timeout(Duration::from_millis(16)) {
                Ok(update) => desired = update,
                Err(mpsc::RecvTimeoutError::Disconnected) => return,
                Err(mpsc::RecvTimeoutError::Timeout) => {}
            }
        }
    });
    ready
}

pub fn run(entries: Vec<Shortcut>, app: String, prefix: String) -> anyhow::Result<()> {
    run_live(
        PanelData {
            entries,
            app,
            prefix,
            visible: true,
        },
        None,
    )
}

pub fn run_worker() -> anyhow::Result<()> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let input = std::io::stdin();
        for line in input.lock().lines() {
            let Ok(line) = line else {
                break;
            };
            match serde_json::from_str::<PanelData>(&line) {
                Ok(data) => {
                    if tx.send(data).is_err() {
                        break;
                    }
                }
                Err(error) => {
                    eprintln!("无效面板更新：{error}");
                    break;
                }
            }
        }
    });
    let initial = rx.recv().context("未收到初始面板数据")?;
    run_live(initial, Some(rx))
}

fn run_live(initial: PanelData, updates: Option<mpsc::Receiver<PanelData>>) -> anyhow::Result<()> {
    let failure = std::rc::Rc::new(std::cell::RefCell::new(None));
    let result = failure.clone();
    Application::new().run(move |cx: &mut App| {
        cx.on_window_closed(|cx| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();
        let screen = screen_size(cx);
        let wanted = Arc::new(AtomicBool::new(initial.visible));
        let (panel, fitted) = Panel::fit(initial.entries, initial.app, initial.prefix, screen);
        let bounds = Bounds::centered(None, fitted, cx);
        let (resize_tx, resize_rx) = mpsc::channel();
        let ready = niri_geometry(fitted, screen, resize_rx, wanted.clone());
        if let Err(error) = cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                app_id: Some("io.whynome.WhyNoMe".into()),
                focus: false,
                titlebar: None,
                ..Default::default()
            },
            |window, cx| {
                window.set_window_title(&format!("WhyNoMe · {} · preparing", panel.prefix));
                let view = cx.new(|_| panel);
                let weak = view.downgrade();
                window
                    .spawn(cx, async move |cx| {
                        let mut shown = false;
                        loop {
                            cx.background_executor()
                                .timer(Duration::from_millis(16))
                                .await;
                            let mut newest = None;
                            let mut closed = false;
                            if let Some(updates) = &updates {
                                loop {
                                    match updates.try_recv() {
                                        Ok(data) => newest = Some(data),
                                        Err(mpsc::TryRecvError::Empty) => break,
                                        Err(mpsc::TryRecvError::Disconnected) => {
                                            closed = true;
                                            break;
                                        }
                                    }
                                }
                            }
                            if closed {
                                let _ = cx.update(|window, _| window.remove_window());
                                break;
                            }
                            let reveal = ready.load(Ordering::Acquire) && !shown;
                            if newest.is_some() || reveal {
                                if weak
                                    .update_in(cx, |panel, window, cx| {
                                        if let Some(data) = newest {
                                            wanted.store(data.visible, Ordering::Release);
                                            let (next, size) = Panel::fit(
                                                data.entries,
                                                data.app,
                                                data.prefix,
                                                screen,
                                            );
                                            *panel = next;
                                            if std::env::var_os("NIRI_SOCKET").is_some() {
                                                let _ = resize_tx.send(size);
                                            } else {
                                                window.resize(size);
                                            }
                                        }
                                        let suffix = if ready.load(Ordering::Acquire) {
                                            ""
                                        } else {
                                            " · preparing"
                                        };
                                        window.set_window_title(&format!(
                                            "WhyNoMe · {}{}",
                                            panel.prefix, suffix
                                        ));
                                        cx.notify();
                                    })
                                    .is_err()
                                {
                                    break;
                                }
                                if reveal {
                                    shown = true;
                                }
                            }
                            if weak.upgrade().is_none() {
                                break;
                            }
                        }
                    })
                    .detach();
                view
            },
        ) {
            *failure.borrow_mut() = Some(error.context("无法打开 GPUI 面板"));
            cx.quit();
        }
    });
    match result.take() {
        Some(error) => Err(error),
        None => Ok(()),
    }
}
