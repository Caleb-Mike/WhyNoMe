//! Passive Linux input reader. No grabs, input injection, or key logging.
use crate::{
    catalog::Catalog,
    panel_data::PanelData,
    resident::{Control, KeyboardStatus, Status},
    trigger::{Effect, Hold},
};
use anyhow::{Context, Result, ensure};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    os::unix::fs::OpenOptionsExt,
    path::{Path, PathBuf},
    process::{Child, ChildStdin, Command, Stdio},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

struct Device {
    file: File,
    pending: Vec<u8>,
    held: BTreeSet<u16>,
}
#[derive(Default)]
struct Panel {
    child: Option<Child>,
    input: Option<ChildStdin>,
    prefix: Option<String>,
    visible: bool,
}
impl Panel {
    fn hide(&mut self) {
        self.input.take();
        self.prefix = None;
        self.visible = false;
        if let Some(mut child) = self.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
    fn update(&mut self, data: PanelData) -> Result<()> {
        if self
            .child
            .as_mut()
            .is_some_and(|child| child.try_wait().ok().flatten().is_some())
        {
            self.hide();
        }
        if self.child.is_none() {
            let mut child = Command::new(std::env::current_exe()?)
                .arg("panel-worker")
                .stdin(Stdio::piped())
                .spawn()
                .context("无法启动面板")?;
            self.input = child.stdin.take();
            self.child = Some(child);
        }
        let input = self.input.as_mut().context("面板控制通道不可用")?;
        serde_json::to_writer(&mut *input, &data)?;
        input.write_all(b"\n")?;
        input.flush()?;
        self.prefix = Some(data.prefix);
        self.visible = data.visible;
        Ok(())
    }
}
impl Drop for Panel {
    fn drop(&mut self) {
        self.hide();
    }
}

fn snapshot(
    catalog: &Catalog,
    terminal_tools: &[String],
    prefix: Option<String>,
    visible: bool,
) -> Result<PanelData> {
    let app = crate::focused_app().ok().flatten();
    let mut scopes: Vec<_> = app.iter().map(|id| format!("app:{id}")).collect();
    if app
        .as_deref()
        .is_some_and(|id| matches!(id, "kitty" | "com.mitchellh.ghostty" | "Alacritty" | "foot"))
    {
        scopes.extend(terminal_tools.iter().map(|tool| format!("tool:{tool}")));
    }
    let keys = prefix
        .as_deref()
        .map(|p| crate::catalog::chord(p, true))
        .transpose()?
        .unwrap_or_default();
    Ok(PanelData {
        entries: catalog.select(&scopes, &keys),
        app: app.unwrap_or_else(|| "desktop".into()),
        prefix: prefix.unwrap_or_else(|| "全部按键".into()),
        visible,
    })
}

pub struct Chord {
    groups: Vec<Vec<u16>>,
    pub prefix: Option<String>,
    pub label: String,
}
impl Chord {
    pub fn parse(value: &str) -> Result<Self> {
        let mut groups = vec![];
        let mut modifiers = vec![];
        for key in value.split('+').map(str::trim) {
            let group = match key {
                "Ctrl" => vec![29, 97],
                "Shift" => vec![42, 54],
                "Alt" => vec![56, 100],
                "Super" => vec![125, 126],
                _ => {
                    let n = key
                        .strip_prefix('F')
                        .and_then(|n| n.parse::<u16>().ok())
                        .filter(|n| (1..=12).contains(n))
                        .with_context(|| {
                            format!("全局监听目前支持修饰键组合或 F1–F12 提示键，不能使用 {key}")
                        })?;
                    vec![if n <= 10 { 58 + n } else { 76 + n }]
                }
            };
            ensure!(!groups.contains(&group), "重复触发键 {key}");
            if matches!(key, "Ctrl" | "Shift" | "Alt" | "Super") {
                modifiers.push(key);
            }
            groups.push(group);
        }
        let prefix = if modifiers.len() == groups.len() {
            Some(modifiers.join("+"))
        } else {
            None
        };
        Ok(Self {
            groups,
            prefix,
            label: value.to_owned(),
        })
    }
    fn down(&self, held: &BTreeSet<u16>) -> bool {
        self.groups
            .iter()
            .all(|g| g.iter().any(|k| held.contains(k)))
    }
    fn released(&self, held: &BTreeSet<u16>) -> bool {
        self.groups.iter().flatten().all(|k| !held.contains(k))
    }
    fn contains(&self, code: u16) -> bool {
        self.groups.iter().flatten().any(|k| *k == code)
    }
}

/// Default mode derives its prefix from every currently held modifier.
/// Fixed prompts are retained only for explicitly configured dedicated keys.
pub enum Trigger {
    Automatic,
    Fixed(Chord),
}
impl Trigger {
    pub fn parse(value: &str) -> Result<Self> {
        if value == "auto" {
            Ok(Self::Automatic)
        } else {
            Ok(Self::Fixed(Chord::parse(value)?))
        }
    }
    fn released(&self, held: &BTreeSet<u16>) -> bool {
        match self {
            Self::Automatic => modifier_mask(held) == 0,
            Self::Fixed(c) => c.released(held),
        }
    }
    fn contains(&self, code: u16) -> bool {
        match self {
            Self::Automatic => is_modifier(code),
            Self::Fixed(c) => c.contains(code),
        }
    }
    fn down(&self, held: &BTreeSet<u16>) -> bool {
        match self {
            Self::Automatic => modifier_mask(held) != 0,
            Self::Fixed(c) => c.down(held),
        }
    }
    fn supports_keys(&self, words: &[u64]) -> bool {
        let has = |code: u16| {
            words
                .get(usize::from(code) / 64)
                .is_some_and(|word| word & (1 << (usize::from(code) % 64)) != 0)
        };
        match self {
            Self::Automatic => [29, 97, 42, 54, 56, 100, 125, 126].into_iter().any(has),
            Self::Fixed(chord) => chord.groups.iter().flatten().copied().any(has),
        }
    }
    fn label(&self) -> String {
        match self {
            Self::Automatic => "任意修饰键".into(),
            Self::Fixed(c) => c.label.clone(),
        }
    }
}
fn is_modifier(code: u16) -> bool {
    matches!(code, 29 | 97 | 56 | 100 | 42 | 54 | 125 | 126)
}
fn modifier_mask(held: &BTreeSet<u16>) -> u8 {
    [
        (1, [29, 97]),
        (2, [56, 100]),
        (4, [42, 54]),
        (8, [125, 126]),
    ]
    .into_iter()
    .fold(0, |mask, (bit, keys)| {
        mask | if keys.iter().any(|key| held.contains(key)) {
            bit
        } else {
            0
        }
    })
}
fn modifier_prefix(mask: u8) -> String {
    [(1, "Ctrl"), (2, "Alt"), (4, "Shift"), (8, "Super")]
        .into_iter()
        .filter_map(|(bit, name)| (mask & bit != 0).then_some(name))
        .collect::<Vec<_>>()
        .join("+")
}

struct Session {
    trigger: Trigger,
    hold: Hold,
    previous_down: bool,
    modifiers: u8,
    suppressed: bool,
}
impl Session {
    fn prefix(&self) -> Option<String> {
        match &self.trigger {
            Trigger::Automatic => (self.modifiers != 0).then(|| modifier_prefix(self.modifiers)),
            Trigger::Fixed(c) => c.prefix.clone(),
        }
    }
    fn auto_event(
        &mut self,
        held: &BTreeSet<u16>,
        code: u16,
        pressed: bool,
        now: Duration,
    ) -> Effect {
        let previous = self.modifiers;
        self.modifiers = modifier_mask(held);
        self.previous_down = self.modifiers != 0;
        if self.modifiers == 0 {
            self.suppressed = false;
            return self.hold.release();
        }
        if pressed && !is_modifier(code) {
            self.suppressed = true;
            return self.hold.cancel();
        }
        if previous == self.modifiers {
            return Effect::None;
        }
        // Releasing any logical modifier closes the panel, even if another
        // modifier is still held. Do not re-open within this same hold.
        if previous & !self.modifiers != 0 {
            self.suppressed = true;
            return self.hold.cancel();
        }
        if self.suppressed {
            return Effect::None;
        }
        if held.iter().any(|key| !is_modifier(*key)) {
            self.suppressed = true;
            return self.hold.cancel();
        }
        if self.hold.is_visible() {
            return Effect::Refresh;
        }
        // A continuous hold is timed from its first modifier; adding another
        // modifier changes the filter without restarting that timer.
        self.hold.press(now);
        Effect::None
    }
    fn event(&mut self, held: &BTreeSet<u16>, code: u16, pressed: bool, now: Duration) -> Effect {
        if matches!(self.trigger, Trigger::Automatic) {
            return self.auto_event(held, code, pressed, now);
        }
        let down = self.trigger.down(held);
        // A real shortcut cancels both pending and visible hints. Wait for the
        // trigger to be fully released before allowing another hint.
        if pressed && !self.trigger.contains(code) && (down || self.previous_down) {
            self.suppressed = true;
            self.previous_down = down;
            return self.hold.cancel();
        }
        let effect = if !down && self.previous_down {
            self.hold.release()
        } else {
            Effect::None
        };
        if self.trigger.released(held) {
            self.suppressed = false;
        }
        if down && !self.previous_down && !self.suppressed {
            self.hold.press(now);
        }
        self.previous_down = down;
        effect
    }
    fn reset(&mut self) -> Effect {
        self.previous_down = false;
        self.modifiers = 0;
        self.suppressed = true;
        self.hold.cancel()
    }
    fn input_lost(&mut self, remaining: &BTreeSet<u16>) -> Effect {
        let effect = self.reset();
        // Losing the only held modifier is already a full release. Do not
        // swallow the first fresh press on a reconnected keyboard.
        self.suppressed = !self.trigger.released(remaining);
        effect
    }
}

fn keyboard_paths(trigger: &Trigger) -> Vec<PathBuf> {
    let Ok(paths) = fs::read_dir("/sys/class/input") else {
        return vec![];
    };
    let mut paths: Vec<_> = paths
        .filter_map(|p| p.ok())
        .filter(|p| p.file_name().to_string_lossy().starts_with("event"))
        .filter(|p| {
            let Ok(bits) = fs::read_to_string(p.path().join("device/capabilities/key")) else {
                return false;
            };
            let words: Vec<_> = bits
                .split_whitespace()
                .rev()
                .filter_map(|s| u64::from_str_radix(s, 16).ok())
                .collect();
            trigger.supports_keys(&words)
        })
        .map(|p| Path::new("/dev/input").join(p.file_name()))
        .collect();
    paths.sort();
    paths
}

fn keyboard_status(paths: &[PathBuf], devices: &BTreeMap<PathBuf, Device>) -> Vec<KeyboardStatus> {
    paths
        .iter()
        .map(|path| {
            let canonical = fs::canonicalize(path).unwrap_or_else(|_| path.clone());
            let name = canonical
                .file_name()
                .and_then(|file| {
                    fs::read_to_string(Path::new("/sys/class/input").join(file).join("device/name"))
                        .ok()
                })
                .map(|name| name.trim().to_owned())
                .unwrap_or_else(|| {
                    path.file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .into_owned()
                });
            KeyboardStatus {
                path: path.clone(),
                name,
                listening: devices.contains_key(path),
            }
        })
        .collect()
}
fn open_device(path: &Path) -> Result<Device> {
    let file = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NONBLOCK)
        .open(path)
        .with_context(|| format!("无法读取键盘设备 {}", path.display()))?;
    Ok(Device {
        file,
        pending: vec![],
        held: BTreeSet::new(),
    })
}

pub fn watch(
    trigger: Trigger,
    threshold: Duration,
    explicit: Vec<PathBuf>,
    catalog: Catalog,
    terminal_tools: Vec<String>,
    root: &Path,
) -> Result<()> {
    let paths = if explicit.is_empty() {
        keyboard_paths(&trigger)
    } else {
        explicit.clone()
    };
    let mut devices = BTreeMap::new();
    for path in &paths {
        match open_device(path) {
            Ok(device) => {
                devices.insert(path.clone(), device);
            }
            Err(error)
                if !explicit.is_empty()
                    && !error.downcast_ref::<std::io::Error>().is_some_and(|error| {
                        error.kind() == std::io::ErrorKind::PermissionDenied
                    }) =>
            {
                return Err(error);
            }
            Err(_) => {}
        }
    }
    if devices.is_empty() {
        eprintln!("尚无键盘读取权限；WhyNoMe 保留在状态栏，可从菜单授权键盘读取");
    }
    let control = Arc::new(Control::default());
    control.ready.store(!devices.is_empty(), Ordering::Relaxed);
    let label = trigger.label();
    let initial_status = keyboard_status(&paths, &devices);
    let mut status = Status::start(
        control.clone(),
        label,
        threshold.as_secs_f32(),
        initial_status,
        root,
    )?;
    let stopped = Arc::new(AtomicBool::new(false));
    let signal_ids = [
        signal_hook::flag::register(signal_hook::consts::SIGINT, stopped.clone())?,
        signal_hook::flag::register(signal_hook::consts::SIGTERM, stopped.clone())?,
    ];
    let mut session = Session {
        trigger,
        hold: Hold::new(threshold),
        previous_down: false,
        modifiers: 0,
        suppressed: false,
    };
    let mut panel = Panel::default();
    let mut was_enabled = true;
    let start = Instant::now();
    let mut refresh = Instant::now();
    let event_size = std::mem::size_of::<libc::timeval>() + 8;
    let mut buffer = [0u8; 4096];
    eprintln!(
        "WhyNoMe 正在被动监听 {} 个键盘设备；按实际快捷键或松开触发键即收起",
        devices.len()
    );
    while !stopped.load(Ordering::Relaxed) && !control.stopped.load(Ordering::Relaxed) {
        let mut events = vec![];
        let mut lost = vec![];
        for (path, device) in &mut devices {
            loop {
                match device.file.read(&mut buffer) {
                    Ok(0) => {
                        lost.push(path.clone());
                        break;
                    }
                    Ok(n) => device.pending.extend_from_slice(&buffer[..n]),
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => break,
                    Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                    Err(_) => {
                        lost.push(path.clone());
                        break;
                    }
                }
            }
            let complete = device.pending.len() / event_size * event_size;
            for bytes in device.pending[..complete].chunks_exact(event_size) {
                let offset = event_size - 8;
                let kind = u16::from_ne_bytes(bytes[offset..offset + 2].try_into()?);
                let code = u16::from_ne_bytes(bytes[offset + 2..offset + 4].try_into()?);
                let value = i32::from_ne_bytes(bytes[offset + 4..offset + 8].try_into()?);
                if kind == 0 && code == 3 {
                    lost.push(path.clone());
                    break;
                } // SYN_DROPPED: fail closed.
                if kind != 1 || value == 2 {
                    continue;
                } // Only key edges, never repeats.
                events.push((path.clone(), code, value == 1));
            }
            device.pending.drain(..complete);
        }
        if !lost.is_empty() {
            panel.hide();
            for path in lost {
                devices.remove(&path);
            }
            let remaining = devices
                .values()
                .flat_map(|device| device.held.iter().copied())
                .collect();
            session.input_lost(&remaining);
        }
        let enabled = control.enabled.load(Ordering::Relaxed);
        if !enabled {
            session.reset();
            panel.hide();
        } else if !was_enabled {
            let held = devices
                .values()
                .flat_map(|device| device.held.iter().copied())
                .collect();
            session.suppressed = !session.trigger.released(&held);
        }
        was_enabled = enabled;
        let mut refresh_panel = false;
        // Replay per-device edges in order, preserving modifier state across keyboards.
        for (path, code, pressed) in events {
            let Some(device) = devices.get_mut(&path) else {
                continue;
            };
            if pressed {
                device.held.insert(code);
            } else {
                device.held.remove(&code);
            }
            if !enabled {
                continue;
            }
            let all = devices
                .values()
                .flat_map(|device| device.held.iter().copied())
                .collect();
            match session.event(&all, code, pressed, start.elapsed()) {
                Effect::Hide => {
                    panel.hide();
                    refresh_panel = false;
                }
                Effect::Refresh => refresh_panel = true,
                _ => {}
            }
        }
        let show = enabled && session.hold.tick(start.elapsed()) == Effect::Show;
        if !enabled || !session.hold.is_active() {
            panel.hide();
        } else if show
            || refresh_panel
            || session
                .hold
                .should_prepare(start.elapsed(), Duration::from_millis(800))
        {
            let visible = session.hold.is_visible();
            let prefix = session.prefix();
            let label = prefix.as_deref().unwrap_or("全部按键");
            if panel.prefix.as_deref() != Some(label) || panel.visible != visible {
                let data = snapshot(&catalog, &terminal_tools, prefix, visible)?;
                if data.app == "io.whynome.WhyNoMe.Search" {
                    session.reset();
                    panel.hide();
                } else {
                    panel.update(data)?;
                }
            }
        }

        if refresh.elapsed() >= Duration::from_secs(1) {
            let paths = if explicit.is_empty() {
                keyboard_paths(&session.trigger)
            } else {
                explicit.clone()
            };
            for path in &paths {
                if !devices.contains_key(path)
                    && let Ok(device) = open_device(path)
                {
                    devices.insert(path.clone(), device);
                }
            }
            control.ready.store(!devices.is_empty(), Ordering::Relaxed);
            status.refresh(keyboard_status(&paths, &devices));
            refresh = Instant::now();
        }
        std::thread::sleep(Duration::from_millis(8));
    }
    panel.hide();
    for id in signal_ids {
        signal_hook::low_level::unregister(id);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn capabilities(keys: &[u16]) -> Vec<u64> {
        let mut words = vec![0; 3];
        for &key in keys {
            words[usize::from(key) / 64] |= 1 << (usize::from(key) % 64);
        }
        words
    }
    #[test]
    fn auto_mode_does_not_count_function_only_devices_as_modifier_sources() {
        let touchbar = capabilities(&[59, 88]);
        let keyboard = capabilities(&[30, 57, 29, 42, 56, 125, 59, 88]);
        assert!(!Trigger::Automatic.supports_keys(&touchbar));
        assert!(Trigger::Automatic.supports_keys(&keyboard));
        assert!(Trigger::parse("F12").unwrap().supports_keys(&touchbar));
        assert!(
            !Trigger::parse("Ctrl+Shift")
                .unwrap()
                .supports_keys(&touchbar)
        );
    }
    #[test]
    fn inventory_retains_unreadable_keyboards_when_another_is_listening() {
        let a = PathBuf::from("/test-input/keyboard-a");
        let b = PathBuf::from("/test-input/hhkb");
        let make_device = || Device {
            file: File::open("/dev/null").unwrap(),
            pending: vec![],
            held: BTreeSet::new(),
        };
        let mut devices = BTreeMap::from([(a.clone(), make_device())]);
        let initial = keyboard_status(std::slice::from_ref(&a), &devices);
        let plugged = keyboard_status(&[a.clone(), b.clone()], &devices);
        assert_eq!(initial.len(), 1);
        assert_eq!(plugged.len(), 2);
        assert!(plugged[0].listening);
        assert!(!plugged[1].listening);
        assert_ne!(initial, plugged);
        devices.insert(b.clone(), make_device());
        let authorized = keyboard_status(&[a, b], &devices);
        assert!(authorized.iter().all(|keyboard| keyboard.listening));
        assert_ne!(plugged, authorized);
    }
    #[test]
    fn reconnect_accepts_first_press_but_waits_for_other_held_modifiers() {
        let mut s = auto_session();
        s.event(&BTreeSet::from([125]), 125, true, Duration::ZERO);
        assert_eq!(s.hold.tick(Duration::from_secs(3)), Effect::Show);
        assert_eq!(s.input_lost(&BTreeSet::new()), Effect::Hide);
        s.event(&BTreeSet::from([29]), 29, true, Duration::from_secs(4));
        assert_eq!(s.hold.tick(Duration::from_secs(7)), Effect::Show);
        s.input_lost(&BTreeSet::from([42]));
        s.event(&BTreeSet::from([29, 42]), 29, true, Duration::from_secs(8));
        assert_eq!(s.hold.tick(Duration::from_secs(11)), Effect::None);
        s.event(&BTreeSet::new(), 42, false, Duration::from_secs(12));
        s.event(&BTreeSet::from([29]), 29, true, Duration::from_secs(13));
        assert_eq!(s.hold.tick(Duration::from_secs(16)), Effect::Show);
    }
    fn auto_session() -> Session {
        Session {
            trigger: Trigger::Automatic,
            hold: Hold::new(Duration::from_secs(3)),
            previous_down: false,
            modifiers: 0,
            suppressed: false,
        }
    }
    #[test]
    fn each_modifier_selects_its_own_prefix_and_release_hides() {
        for (code, prefix) in [
            (29, "Ctrl"),
            (97, "Ctrl"),
            (56, "Alt"),
            (100, "Alt"),
            (42, "Shift"),
            (54, "Shift"),
            (125, "Super"),
            (126, "Super"),
        ] {
            let mut s = auto_session();
            s.event(&BTreeSet::from([code]), code, true, Duration::ZERO);
            assert_eq!(s.hold.tick(Duration::from_millis(2999)), Effect::None);
            assert_eq!(s.hold.tick(Duration::from_secs(3)), Effect::Show);
            assert_eq!(s.prefix().as_deref(), Some(prefix));
            assert_eq!(
                s.event(&BTreeSet::new(), code, false, Duration::from_secs(4)),
                Effect::Hide
            );
        }
    }
    #[test]
    fn pending_prefix_keeps_timer_visible_prefix_refreshes() {
        let mut s = auto_session();
        s.event(&BTreeSet::from([29]), 29, true, Duration::ZERO);
        s.event(&BTreeSet::from([29, 42]), 42, true, Duration::from_secs(2));
        assert_eq!(s.hold.tick(Duration::from_millis(2999)), Effect::None);
        assert_eq!(s.hold.tick(Duration::from_secs(3)), Effect::Show);
        assert_eq!(s.prefix().as_deref(), Some("Ctrl+Shift"));
        assert_eq!(
            s.event(
                &BTreeSet::from([29, 42, 125]),
                125,
                true,
                Duration::from_secs(6)
            ),
            Effect::Refresh
        );
        assert_eq!(s.prefix().as_deref(), Some("Ctrl+Shift+Super"));
        assert_eq!(
            s.event(
                &BTreeSet::from([29, 42]),
                125,
                false,
                Duration::from_secs(7)
            ),
            Effect::Hide
        );
        s.event(
            &BTreeSet::from([29, 42, 125]),
            125,
            true,
            Duration::from_secs(8),
        );
        assert_eq!(s.hold.tick(Duration::from_secs(12)), Effect::None);
    }
    #[test]
    fn auto_shortcut_blocks_reopening_until_all_modifiers_are_up() {
        let mut s = auto_session();
        s.event(&BTreeSet::from([125]), 125, true, Duration::ZERO);
        assert_eq!(s.hold.tick(Duration::from_secs(3)), Effect::Show);
        assert_eq!(
            s.event(&BTreeSet::from([125, 20]), 20, true, Duration::from_secs(4)),
            Effect::Hide
        );
        s.event(&BTreeSet::from([125]), 20, false, Duration::from_secs(5));
        s.event(&BTreeSet::from([125, 29]), 29, true, Duration::from_secs(6));
        assert_eq!(s.hold.tick(Duration::from_secs(10)), Effect::None);
        s.event(&BTreeSet::new(), 125, false, Duration::from_secs(11));
        s.event(&BTreeSet::from([29]), 29, true, Duration::from_secs(12));
        assert_eq!(s.hold.tick(Duration::from_secs(15)), Effect::Show);
        assert_eq!(s.prefix().as_deref(), Some("Ctrl"));
    }
    fn session() -> Session {
        Session {
            trigger: Trigger::parse("Ctrl+Shift").unwrap(),
            hold: Hold::new(Duration::from_secs(3)),
            previous_down: false,
            modifiers: 0,
            suppressed: false,
        }
    }
    #[test]
    fn release_or_shortcut_hides_and_waits_for_full_release() {
        let mut s = session();
        let held = BTreeSet::from([29, 42]);
        s.event(&held, 42, true, Duration::ZERO);
        assert_eq!(s.hold.tick(Duration::from_secs(3)), Effect::Show);
        assert_eq!(
            s.event(&BTreeSet::from([29]), 42, false, Duration::from_secs(4)),
            Effect::Hide
        );
        let mut s = session();
        s.event(&held, 42, true, Duration::ZERO);
        assert_eq!(s.hold.tick(Duration::from_secs(3)), Effect::Show);
        assert_eq!(
            s.event(
                &BTreeSet::from([29, 42, 46]),
                46,
                true,
                Duration::from_secs(4)
            ),
            Effect::Hide
        );
        assert_eq!(s.hold.tick(Duration::from_secs(10)), Effect::None);
        s.event(&BTreeSet::from([29]), 42, false, Duration::from_secs(11));
        s.event(&held, 42, true, Duration::from_secs(12));
        assert_eq!(s.hold.tick(Duration::from_secs(16)), Effect::None);
        s.event(&BTreeSet::new(), 29, false, Duration::from_secs(17));
        s.event(&held, 42, true, Duration::from_secs(18));
        assert_eq!(s.hold.tick(Duration::from_secs(21)), Effect::Show);
    }
    #[test]
    fn shortcut_before_threshold_never_opens() {
        let mut s = session();
        s.event(&BTreeSet::from([29, 42]), 42, true, Duration::ZERO);
        s.event(
            &BTreeSet::from([29, 42, 46]),
            46,
            true,
            Duration::from_secs(1),
        );
        assert_eq!(s.hold.tick(Duration::from_secs(5)), Effect::None);
        assert_eq!(s.reset(), Effect::None);
        assert!(!Trigger::parse("Ctrl+Shift").unwrap().contains(46));
    }
}
