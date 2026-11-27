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
    fs::create_dir_all(root)?;
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(root.join("resident.lock"))?;
    // The descriptor stays alive until the resident process exits.
    if unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } != 0 {
        let error = std::io::Error::last_os_error();
        if error.kind() == std::io::ErrorKind::WouldBlock {
            eprintln!("WhyNoMe 已在状态栏运行");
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
    pub authorization: Vec<std::path::PathBuf>,
}
#[cfg(feature = "tray")]
impl Tray {
    fn description(&self) -> String {
        if !self.control.enabled.load(Ordering::Relaxed) {
            return "已暂停快捷键提示".into();
        }
        if !self.control.ready.load(Ordering::Relaxed) {
            return "需要键盘读取授权".into();
        }
        format!(
            "长按 {} {:.1} 秒显示，松开即收起",
            self.trigger, self.seconds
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
        use ksni::menu::{CheckmarkItem, StandardItem};
        let mut menu = vec![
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
        if !self.control.ready.load(Ordering::Relaxed) {
            menu.push(
                StandardItem {
                    label: "授权键盘读取…".into(),
                    enabled: !self.authorization.is_empty(),
                    activate: Box::new(|this: &mut Self| {
                        let paths = this.authorization.clone();
                        // Only invoked by the user's explicit tray-menu click. Polkit
                        // handles authentication; no password reaches this application.
                        std::thread::spawn(move || {
                            let acl = format!("u:{}:r", unsafe { libc::geteuid() });
                            for path in paths {
                                match std::process::Command::new("pkexec")
                                    .arg("/usr/bin/setfacl")
                                    .args(["-m", &acl])
                                    .arg(&path)
                                    .status()
                                {
                                    Ok(status) if status.success() => {}
                                    _ => {
                                        eprintln!("键盘授权未完成：{}", path.display());
                                        break;
                                    }
                                }
                            }
                        });
                    }),
                    ..Default::default()
                }
                .into(),
            );
        }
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
    last: (bool, bool),
}
impl Status {
    pub fn start(
        control: Arc<Control>,
        trigger: String,
        seconds: f32,
        authorization: Vec<std::path::PathBuf>,
    ) -> Result<Self> {
        #[cfg(feature = "tray")]
        {
            use ksni::blocking::TrayMethods;
            let handle = Tray {
                control: control.clone(),
                trigger,
                seconds,
                authorization,
            }
            .spawn()
            .context("无法连接状态栏托盘")?;
            Ok(Self {
                handle,
                control,
                last: (false, false),
            })
        }
        #[cfg(not(feature = "tray"))]
        {
            let _ = (control, trigger, seconds, authorization);
            Ok(Self {})
        }
    }
    pub fn refresh(&mut self) {
        #[cfg(feature = "tray")]
        {
            let current = (
                self.control.ready.load(Ordering::Relaxed),
                self.control.enabled.load(Ordering::Relaxed),
            );
            if current != self.last {
                let _ = self.handle.update(|_| {});
                self.last = current;
            }
        }
    }
}
impl Drop for Status {
    fn drop(&mut self) {
        #[cfg(feature = "tray")]
        self.handle.shutdown().wait();
    }
}
