use anyhow::{Context, Result};
#[cfg(feature = "tray")]
use std::sync::atomic::Ordering;
use std::{
    fs::{self, File, OpenOptions},
    os::fd::AsRawFd,
    path::Path,
    sync::{Arc, atomic::AtomicBool},
};

pub struct Control {
    pub enabled: AtomicBool,
    pub stopped: AtomicBool,
    pub ready: AtomicBool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeyboardStatus {
    pub path: std::path::PathBuf,
    pub name: String,
    pub listening: bool,
}

#[cfg(feature = "tray")]
fn authorization_path(path: &Path) -> Option<std::path::PathBuf> {
    use std::os::unix::fs::FileTypeExt;
    let path = fs::canonicalize(path).ok()?;
    let name = path.file_name()?.to_str()?;
    let index = name.strip_prefix("event")?;
    if path.parent()? != Path::new("/dev/input")
        || index.is_empty()
        || !index.bytes().all(|c| c.is_ascii_digit())
        || !fs::metadata(&path).ok()?.file_type().is_char_device()
    {
        return None;
    }
    Some(path)
}

#[cfg(feature = "tray")]
fn authorize(paths: Vec<std::path::PathBuf>) {
    // The menu callback is the user's explicit request. Polkit owns the
    // authentication dialog; passwords never enter this process.
    std::thread::spawn(move || {
        let acl = format!("u:{}:r", unsafe { libc::geteuid() });
        let paths: Vec<_> = paths
            .iter()
            .filter_map(|path| authorization_path(path))
            .collect();
        if paths.is_empty() {
            return;
        }
        match std::process::Command::new("pkexec")
            .arg("/usr/bin/setfacl")
            .args(["-m", &acl])
            .args(paths)
            .status()
        {
            Ok(status) if status.success() => {}
            _ => eprintln!("键盘授权未完成"),
        }
    });
}
#[cfg(feature = "tray")]
fn authorize_all() {
    std::thread::spawn(|| {
        match std::process::Command::new("pkexec")
            .args([
                "/bin/sh",
                "-c",
                include_str!("../packaging/authorize-keyboards.sh"),
            ])
            .status()
        {
            Ok(status) if status.success() => {}
            _ => eprintln!("全键盘授权未完成"),
        }
    });
}

#[cfg(feature = "tray")]
fn open_search(root: &Path) {
    let root = root.to_owned();
    std::thread::spawn(move || {
        let result = (|| -> Result<()> {
            std::process::Command::new(std::env::current_exe()?)
                .arg("--config-dir")
                .arg(root)
                .arg("search")
                .spawn()?
                .wait()?;
            Ok(())
        })();
        if let Err(error) = result {
            eprintln!("无法打开查询界面：{error:#}");
        }
    });
}

impl Default for Control {
    fn default() -> Self {
        Self {
            enabled: AtomicBool::new(true),
            stopped: AtomicBool::new(false),
            ready: AtomicBool::new(false),
        }
    }
}

pub fn lock(root: &Path) -> Result<Option<File>> {
    lock_named(root, "resident.lock")
}

pub fn lock_named(root: &Path, name: &str) -> Result<Option<File>> {
    fs::create_dir_all(root)?;
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(root.join(name))?;
    // The descriptor stays alive until the resident process exits.
    if unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } != 0 {
        let error = std::io::Error::last_os_error();
        if error.kind() == std::io::ErrorKind::WouldBlock {
            eprintln!("WhyNoMe 实例已运行：{name}");
            return Ok(None);
        }
        return Err(error).context("无法锁定 WhyNoMe 常驻实例");
    }
    Ok(Some(file))
}

#[cfg(feature = "tray")]
pub struct Tray {
    pub control: Arc<Control>,
    pub trigger: String,
    pub seconds: f32,
    pub keyboards: Vec<KeyboardStatus>,
    pub root: std::path::PathBuf,
}
#[cfg(feature = "tray")]
impl Tray {
    fn description(&self) -> String {
        let listening = self.keyboards.iter().filter(|k| k.listening).count();
        let pending = self.keyboards.len() - listening;
        if !self.control.enabled.load(Ordering::Relaxed) {
            return "已暂停快捷键提示".into();
        }
        if !self.control.ready.load(Ordering::Relaxed) {
            return if self.keyboards.is_empty() {
                "未发现可用键盘".into()
            } else {
                format!("需要键盘读取授权（{} 个）", pending)
            };
        }
        format!(
            "已监听 {} 个键盘{} · 长按 {} {:.1} 秒",
            listening,
            if pending == 0 {
                String::new()
            } else {
                format!("，{} 个待授权", pending)
            },
            self.trigger,
            self.seconds,
        )
    }
}
#[cfg(feature = "tray")]
impl ksni::Tray for Tray {
    fn id(&self) -> String {
        "io.whynome.WhyNoMe".into()
    }
    fn title(&self) -> String {
        format!("WhyNoMe · {}", self.description())
    }
    fn activate(&mut self, _: i32, _: i32) {
        open_search(&self.root);
    }
    fn icon_name(&self) -> String {
        "input-keyboard-symbolic".into()
    }
    fn tool_tip(&self) -> ksni::ToolTip {
        ksni::ToolTip {
            title: "WhyNoMe".into(),
            description: self.description(),
            ..Default::default()
        }
    }
    fn menu(&self) -> Vec<ksni::MenuItem<Self>> {
        use ksni::menu::{CheckmarkItem, StandardItem, SubMenu};
        let mut menu = vec![
            StandardItem {
                label: "打开快捷键查询".into(),
                icon_name: "system-search".into(),
                activate: Box::new(|this: &mut Self| open_search(&this.root)),
                ..Default::default()
            }
            .into(),
            StandardItem {
                label: self.description(),
                enabled: false,
                ..Default::default()
            }
            .into(),
            CheckmarkItem {
                label: "启用快捷键提示".into(),
                checked: self.control.enabled.load(Ordering::Relaxed),
                activate: Box::new(|this: &mut Self| {
                    this.control.enabled.fetch_xor(true, Ordering::Relaxed);
                }),
                ..Default::default()
            }
            .into(),
        ];
        menu.push(
            StandardItem {
                label: "一次授权所有键盘（含以后接入）…".into(),
                activate: Box::new(|_: &mut Self| authorize_all()),
                ..Default::default()
            }
            .into(),
        );
        menu.push(
            SubMenu {
                label: "键盘".into(),
                submenu: self
                    .keyboards
                    .iter()
                    .map(|keyboard| {
                        let path = keyboard.path.clone();
                        StandardItem {
                            label: format!(
                                "{} · {}",
                                keyboard.name,
                                if keyboard.listening {
                                    "监听中"
                                } else if authorization_path(&keyboard.path).is_some() {
                                    "点击授权…"
                                } else {
                                    "无法读取"
                                }
                            ),
                            enabled: !keyboard.listening
                                && authorization_path(&keyboard.path).is_some(),
                            activate: Box::new(move |_: &mut Self| authorize(vec![path.clone()])),
                            ..Default::default()
                        }
                        .into()
                    })
                    .collect(),
                ..Default::default()
            }
            .into(),
        );
        menu.push(ksni::MenuItem::Separator);
        menu.push(
            StandardItem {
                label: "退出 WhyNoMe".into(),
                icon_name: "application-exit".into(),
                activate: Box::new(|this: &mut Self| {
                    this.control.stopped.store(true, Ordering::Relaxed);
                }),
                ..Default::default()
            }
            .into(),
        );
        menu
    }
}

pub struct Status {
    #[cfg(feature = "tray")]
    handle: ksni::blocking::Handle<Tray>,
    #[cfg(feature = "tray")]
    control: Arc<Control>,
    #[cfg(feature = "tray")]
    last: (bool, bool, Vec<KeyboardStatus>),
}
impl Status {
    pub fn start(
        control: Arc<Control>,
        trigger: String,
        seconds: f32,
        keyboards: Vec<KeyboardStatus>,
        root: &Path,
    ) -> Result<Self> {
        #[cfg(feature = "tray")]
        {
            use ksni::blocking::TrayMethods;
            let handle = Tray {
                control: control.clone(),
                trigger,
                seconds,
                keyboards,
                root: root.to_owned(),
            }
            .spawn()
            .context("无法连接状态栏托盘")?;
            Ok(Self {
                handle,
                control,
                last: (false, false, vec![]),
            })
        }
        #[cfg(not(feature = "tray"))]
        {
            let _ = (control, trigger, seconds, keyboards, root);
            Ok(Self {})
        }
    }
    pub fn refresh(&mut self, keyboards: Vec<KeyboardStatus>) {
        #[cfg(feature = "tray")]
        {
            let current = (
                self.control.ready.load(Ordering::Relaxed),
                self.control.enabled.load(Ordering::Relaxed),
                keyboards.clone(),
            );
            if current != self.last {
                let _ = self.handle.update(move |tray| {
                    tray.keyboards = keyboards;
                });
                self.last = current;
            }
        }
        #[cfg(not(feature = "tray"))]
        let _ = keyboards;
    }
}
impl Drop for Status {
    fn drop(&mut self) {
        #[cfg(feature = "tray")]
        self.handle.shutdown().wait();
    }
}
