use crate::{
    catalog::{Catalog, Shortcut},
    key_capture::{self, KeyCapture},
    presentation::{DisplayRow, display_row},
    resident, search,
    shortcuts_inhibit::ShortcutInhibitor,
    text_input::{self, TextInput},
};
use anyhow::Result;
use gpui::{
    App, Application, Bounds, ClipboardItem, Context, Entity, FocusHandle, Focusable, KeyDownEvent,
    ModifiersChangedEvent, MouseButton, SharedString, UniformListScrollHandle, Window,
    WindowBounds, WindowOptions, div, prelude::*, px, rgb, size,
};
use std::{
    io::Read,
    os::unix::{
        fs::PermissionsExt,
        net::{UnixListener, UnixStream},
    },
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    time::Duration,
};

#[derive(serde::Serialize, serde::Deserialize)]
struct SearchRequest {
    query: Option<String>,
    #[serde(default)]
    record: bool,
    #[serde(default)]
    toggle: bool,
}

struct SearchWindow {
    entries: Vec<Shortcut>,
    rows: Vec<DisplayRow>,
    input: Entity<TextInput>,
    target: String,
    targets: Vec<String>,
    scroll: UniformListScrollHandle,
    query: String,
    capture: KeyCapture,
    recording: bool,
    capture_focus: FocusHandle,
    inhibitor: Option<ShortcutInhibitor>,
    inhibition_active: bool,
}
impl SearchWindow {
    fn refresh(&mut self, cx: &mut Context<Self>) {
        self.query = self.input.read(cx).text().to_owned();
        self.rows = self
            .entries
            .iter()
            .filter(|s| {
                search::matches(s, &self.query) && search::matches_keys(s, &self.capture.chord)
            })
            .map(|s| display_row(s.clone()))
            .filter(|r| self.target.is_empty() || group(&r.target) == self.target)
            .collect();
        self.scroll.scroll_to_item(0, gpui::ScrollStrategy::Top);
        cx.notify();
    }
    fn key_down(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if !self.recording || !self.capture_focus.is_focused(window) {
            return;
        }
        cx.stop_propagation();
        window.prevent_default();
        if event.is_held {
            return;
        }
        if event.keystroke.key == "escape" && !event.keystroke.modifiers.modified() {
            self.stop_recording();
            window.focus(&self.input.focus_handle(cx));
            cx.notify();
            return;
        }
        if let Some(key) = key_capture::key_name(&event.keystroke.key) {
            self.capture
                .press(key_capture::modifiers(event.keystroke.modifiers), key);
            self.refresh(cx);
        }
    }
    fn modifiers_changed(
        &mut self,
        event: &ModifiersChangedEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.recording && self.capture_focus.is_focused(window) {
            self.capture
                .modifiers(key_capture::modifiers(event.modifiers));
            self.refresh(cx);
        }
    }
    fn stop_recording(&mut self) {
        self.recording = false;
        self.inhibitor.take();
        self.inhibition_active = false;
    }
    fn toggle_recording(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.recording {
            self.recording = true;
            self.capture = KeyCapture::default();
            window.focus(&self.capture_focus);
            match ShortcutInhibitor::new(window) {
                Ok(guard) => self.inhibitor = Some(guard),
                Err(error) => eprintln!("无法临时接管桌面快捷键：{error:#}"),
            }
        } else {
            self.stop_recording();
            window.focus(&self.input.focus_handle(cx));
        }
        self.refresh(cx);
    }
    fn row(&self, index: usize) -> gpui::Stateful<gpui::Div> {
        let row = &self.rows[index];
        let keys = row.keys.clone();
        div().id(index).h(px(64.)).pb(px(6.)).child(
            div()
                .size_full()
                .flex()
                .items_center()
                .gap_3()
                .px_3()
                .rounded_md()
                .bg(rgb(0x202738))
                .child(
                    div()
                        .id(("copy", index))
                        .w(px(230.))
                        .flex_shrink_0()
                        .line_clamp(2)
                        .text_color(rgb(0x9fd8cf))
                        .cursor_pointer()
                        .hover(|style| style.text_color(rgb(0xc7fff3)))
                        .on_click(move |_, _, cx| {
                            cx.write_to_clipboard(ClipboardItem::new_string(keys.clone()))
                        })
                        .child(row.keys.clone()),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .line_clamp(2)
                        .child(row.action.clone()),
                )
                .child(
                    div()
                        .w(px(165.))
                        .flex_shrink_0()
                        .line_clamp(2)
                        .text_color(rgb(0xb9c5d9))
                        .child(row.target.clone()),
                ),
        )
    }
}
fn group(target: &str) -> String {
    target.split(" · ").next().unwrap_or(target).to_owned()
}
impl Render for SearchWindow {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        window.set_window_title(&format!(
            "WhyNoMe · 快捷键查询 · {} 条{}{}{}",
            self.rows.len(),
            if self.query.is_empty() {
                String::new()
            } else {
                format!(" · {}", self.query)
            },
            if self.capture.chord.is_empty() {
                String::new()
            } else {
                format!(" · 按键 {}", self.capture.label())
            },
            if self.recording {
                if self.inhibition_active {
                    " · 按键录入中（已接管）"
                } else {
                    " · 按键录入中"
                }
            } else {
                ""
            }
        ));
        let list = if self.rows.is_empty() {
            div()
                .flex_1()
                .flex()
                .items_center()
                .justify_center()
                .text_color(rgb(0x95a5bd))
                .child("没有匹配的快捷键，试试其他关键词或切换到全部")
                .into_any_element()
        } else {
            gpui::uniform_list(
                "search-results",
                self.rows.len(),
                cx.processor(|this, range: std::ops::Range<usize>, _, _| {
                    range.map(|index| this.row(index)).collect::<Vec<_>>()
                }),
            )
            .track_scroll(self.scroll.clone())
            .flex_1()
            .min_h_0()
            .w_full()
            .into_any_element()
        };
        let tabs = std::iter::once(String::new())
            .chain(self.targets.clone())
            .map(|target| {
                let selected = target == self.target;
                let label = if target.is_empty() {
                    "全部".to_owned()
                } else {
                    target.clone()
                };
                div()
                    .id(SharedString::from(format!("target-{target}")))
                    .px_3()
                    .py_1()
                    .rounded_md()
                    .cursor_pointer()
                    .bg(rgb(if selected { 0x2f5a56 } else { 0x202738 }))
                    .text_color(rgb(if selected { 0xc7fff3 } else { 0xb9c5d9 }))
                    .hover(|style| style.bg(rgb(0x35465b)))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.target = target.clone();
                        this.refresh(cx);
                        if this.recording {
                            window.focus(&this.capture_focus);
                        } else {
                            window.focus(&this.input.focus_handle(cx));
                        }
                    }))
                    .child(label)
            })
            .collect::<Vec<_>>();
        div()
            .track_focus(&self.capture_focus)
            .capture_key_down(cx.listener(Self::key_down))
            .on_modifiers_changed(cx.listener(Self::modifiers_changed))
            .size_full()
            .flex()
            .flex_col()
            .gap_3()
            .p_5()
            .bg(rgb(0x151923))
            .text_color(rgb(0xe9edf5))
            .font_family("sans-serif")
            .text_size(px(18.))
            .line_height(px(26.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(div().text_size(px(28.)).child("快捷键查询"))
                    .child(
                        div()
                            .text_color(rgb(0x95a5bd))
                            .child(format!("{} 条", self.rows.len())),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .p_2()
                    .rounded_lg()
                    .border_1()
                    .border_color(rgb(0x4d7978))
                    .bg(rgb(0x202738))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _, _, cx| {
                                    this.stop_recording();
                                    cx.notify();
                                }),
                            )
                            .child(self.input.clone()),
                    )
                    .child(
                        div()
                            .id("record-keys")
                            .px_2()
                            .py_1()
                            .rounded_md()
                            .cursor_pointer()
                            .bg(rgb(if self.recording { 0x2f5a56 } else { 0x35465b }))
                            .on_click(
                                cx.listener(|this, _, window, cx| {
                                    this.toggle_recording(window, cx)
                                }),
                            )
                            .child(if self.recording {
                                "完成录入"
                            } else {
                                "按键录入"
                            }),
                    )
                    .child(
                        div()
                            .id("clear")
                            .px_2()
                            .cursor_pointer()
                            .text_color(rgb(0x9fd8cf))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.stop_recording();
                                this.capture = KeyCapture::default();
                                this.input.update(cx, |input, cx| input.set_text("", cx));
                                this.refresh(cx);
                                window.focus(&this.input.focus_handle(cx));
                            }))
                            .child("清空"),
                    ),
            )
            .when(self.recording || !self.capture.chord.is_empty(), |root| {
                root.child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .px_3()
                        .py_2()
                        .rounded_md()
                        .bg(rgb(0x253b40))
                        .child(div().text_color(rgb(0x9fd8cf)).child(
                            if self.capture.chord.is_empty() {
                                "请直接按键，支持 Ctrl / Alt / Shift / Super 及组合".to_owned()
                            } else {
                                format!("包含按键：{}", self.capture.label())
                            },
                        ))
                        .child(
                            div()
                                .id("clear-keys")
                                .cursor_pointer()
                                .child("清除按键")
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.capture = KeyCapture::default();
                                    this.refresh(cx);
                                    if this.recording {
                                        window.focus(&this.capture_focus);
                                    }
                                })),
                        ),
                )
            })
            .child(div().flex().flex_wrap().gap_2().children(tabs))
            .child(
                div()
                    .flex()
                    .gap_3()
                    .px_3()
                    .text_size(px(15.))
                    .text_color(rgb(0x95a5bd))
                    .child(div().w(px(230.)).flex_shrink_0().child("快捷键"))
                    .child(div().flex_1().child("作用"))
                    .child(div().w(px(165.)).flex_shrink_0().child("作用目标")),
            )
            .child(list)
            .child(
                div()
                    .text_size(px(14.))
                    .text_color(rgb(0x95a5bd))
                    .child(if self.recording {
                        if self.inhibition_active {
                            "直接按组合键筛选，松开保留结果 · Esc 结束录入 · 已临时接管桌面快捷键"
                        } else {
                            "直接按组合键筛选 · Esc 结束录入 · 桌面未接管，系统快捷键可能被拦截"
                        }
                    } else {
                        "Super + / 打开查询 · 按键录入可反查作用 · 点击快捷键复制"
                    }),
            )
    }
}

fn fit_search_window(width: f32, height: f32) {
    if std::env::var_os("NIRI_SOCKET").is_none() {
        return;
    }
    std::thread::spawn(move || {
        for _ in 0..100 {
            if let Ok(output) = std::process::Command::new("niri")
                .args(["msg", "--json", "windows"])
                .output()
                && let Ok(windows) =
                    serde_json::from_slice::<Vec<serde_json::Value>>(&output.stdout)
                && let Some(window) = windows.iter().find(|w| {
                    w["pid"].as_u64() == Some(u64::from(std::process::id()))
                        && w["app_id"] == "io.whynome.WhyNoMe.Search"
                })
                && let Some(id) = window["id"].as_u64()
            {
                let id = id.to_string();
                let width = width.to_string();
                let height = height.to_string();
                let mut actions = vec![];
                if window["is_floating"] != true {
                    actions.push(vec!["move-window-to-floating", "--id", &id]);
                }
                actions.extend([
                    vec!["set-window-width", "--id", &id, &width],
                    vec!["set-window-height", "--id", &id, &height],
                ]);
                for action in actions {
                    let _ = std::process::Command::new("niri")
                        .args(["msg", "action"])
                        .args(action)
                        .output();
                }
                return;
            }
            std::thread::sleep(Duration::from_millis(30));
        }
    });
}

// A tray/CLI request is an explicit request to foreground the query window.
// niri does not grant focus for xdg activation without a compositor token.
fn focus_search_window() {
    if std::env::var_os("NIRI_SOCKET").is_none() {
        return;
    }
    std::thread::spawn(|| {
        let output = std::process::Command::new("niri")
            .args(["msg", "--json", "windows"])
            .output();
        if let Ok(output) = output
            && let Ok(windows) = serde_json::from_slice::<Vec<serde_json::Value>>(&output.stdout)
            && let Some(id) = windows
                .iter()
                .find(|w| {
                    w["pid"].as_u64() == Some(u64::from(std::process::id()))
                        && w["app_id"] == "io.whynome.WhyNoMe.Search"
                })
                .and_then(|w| w["id"].as_u64())
        {
            let _ = std::process::Command::new("niri")
                .args(["msg", "action", "focus-window", "--id", &id.to_string()])
                .output();
        }
    });
}

// Socket lives under the user's config root, protected by a per-root lock.
// Reopening focuses the existing window and optionally updates its query.
pub fn run(
    root: &Path,
    catalog: Catalog,
    query: Option<String>,
    record: bool,
    toggle: bool,
) -> Result<()> {
    let request = SearchRequest {
        query,
        record,
        toggle,
    };
    std::fs::create_dir_all(root)?;
    let socket = root.join("search.sock");
    let Some(_lock) = resident::lock_named(root, "search.lock")? else {
        for _ in 0..30 {
            if let Ok(mut stream) = UnixStream::connect(&socket) {
                serde_json::to_writer(&mut stream, &request)?;
                return Ok(());
            }
            std::thread::sleep(Duration::from_millis(30));
        }
        anyhow::bail!("查询窗口正在启动，请稍后重试");
    };
    if socket.exists() {
        std::fs::remove_file(&socket)?;
    }
    let listener = UnixListener::bind(&socket)?;
    std::fs::set_permissions(&socket, std::fs::Permissions::from_mode(0o600))?;
    listener.set_nonblocking(true)?;
    let stop = Arc::new(AtomicBool::new(false));
    let stopped = stop.clone();
    let (tx, rx) = mpsc::channel();
    let listener_thread = std::thread::spawn(move || {
        while !stopped.load(Ordering::Relaxed) {
            if let Ok((stream, _)) = listener.accept() {
                let _ = stream.set_read_timeout(Some(Duration::from_millis(200)));
                let mut data = String::new();
                if stream.take(8192).read_to_string(&mut data).is_ok()
                    && let Ok(query) = serde_json::from_str::<SearchRequest>(&data)
                    && tx.send(query).is_err()
                {
                    break;
                }
            } else {
                std::thread::sleep(Duration::from_millis(40));
            }
        }
    });
    let entries = catalog.all();
    let failure = std::rc::Rc::new(std::cell::RefCell::new(None));
    let result = failure.clone();
    Application::new().run(move |cx: &mut App| {
        text_input::bind_keys(cx);
        cx.on_window_closed(|cx| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();
        let screen = crate::panel::screen_size(cx);
        let width = 1000_f32.min((screen.0 - 48.).max(760.));
        let height = 680_f32.min((screen.1 - 48.).max(400.));
        let bounds = Bounds::centered(None, size(px(width), px(height)), cx);
        fit_search_window(width, height);
        if let Err(error) = cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                app_id: Some("io.whynome.WhyNoMe.Search".into()),
                window_min_size: Some(size(px(760.), px(400.))),
                focus: true,
                ..Default::default()
            },
            |window, cx| {
                window.set_window_title("WhyNoMe · 快捷键查询");
                let input = cx.new(TextInput::new);
                input.update(cx, |input, cx| {
                    input.set_text(request.query.as_deref().unwrap_or(""), cx)
                });
                let view = cx.new(|cx| {
                    let mut targets: Vec<_> = entries
                        .iter()
                        .map(|s| group(&display_row(s.clone()).target))
                        .collect();
                    targets.sort();
                    targets.dedup();
                    cx.observe(&input, |this: &mut SearchWindow, _, cx| this.refresh(cx))
                        .detach();
                    let mut view = SearchWindow {
                        entries,
                        rows: vec![],
                        input: input.clone(),
                        target: String::new(),
                        targets,
                        scroll: UniformListScrollHandle::new(),
                        query: String::new(),
                        capture: KeyCapture::default(),
                        recording: false,
                        capture_focus: cx.focus_handle(),
                        inhibitor: None,
                        inhibition_active: false,
                    };
                    view.refresh(cx);
                    view
                });
                window.focus(&input.focus_handle(cx));
                let weak = view.downgrade();
                window
                    .spawn(cx, async move |cx| {
                        let mut start_recording = request.record;
                        loop {
                            cx.background_executor()
                                .timer(Duration::from_millis(50))
                                .await;
                            let _ = weak.update_in(cx, |view, window, cx| {
                                if start_recording {
                                    start_recording = false;
                                    view.toggle_recording(window, cx);
                                }
                                let active =
                                    view.inhibitor.as_mut().is_some_and(|guard| guard.active());
                                if view.inhibition_active != active {
                                    view.inhibition_active = active;
                                    cx.notify();
                                }
                            });
                            let mut incoming = None;
                            for query in rx.try_iter() {
                                incoming = Some(query);
                            }
                            if let Some(request) = incoming
                                && weak
                                    .update_in(cx, |view, window, cx| {
                                        if request.toggle {
                                            view.stop_recording();
                                            window.remove_window();
                                            return;
                                        }
                                        if let Some(query) = request.query {
                                            view.target.clear();
                                            view.stop_recording();
                                            view.capture = KeyCapture::default();
                                            view.input
                                                .update(cx, |input, cx| input.set_text(&query, cx));
                                        }
                                        window.activate_window();
                                        focus_search_window();
                                        view.stop_recording();
                                        window.focus(&view.input.focus_handle(cx));
                                        view.refresh(cx);
                                        if request.record {
                                            view.toggle_recording(window, cx);
                                        }
                                    })
                                    .is_err()
                            {
                                break;
                            }
                            if weak.upgrade().is_none() {
                                break;
                            }
                        }
                    })
                    .detach();
                cx.activate(true);
                view
            },
        ) {
            *failure.borrow_mut() = Some(error.context("无法打开快捷键查询窗口"));
            cx.quit();
        }
    });
    stop.store(true, Ordering::Relaxed);
    let _ = listener_thread.join();
    let _ = std::fs::remove_file(socket);
    match result.take() {
        Some(error) => Err(error),
        None => Ok(()),
    }
}
