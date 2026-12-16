//! Scoped Wayland shortcut inhibition on the GPUI window's existing connection.
use anyhow::{Context as _, Result, bail};
use raw_window_handle::{HasDisplayHandle, HasWindowHandle, RawDisplayHandle, RawWindowHandle};
use wayland_client::{
    Connection, Dispatch, EventQueue, Proxy, QueueHandle, delegate_noop,
    globals::{GlobalListContents, registry_queue_init},
    protocol::{wl_registry, wl_seat, wl_surface},
};
use wayland_protocols::wp::keyboard_shortcuts_inhibit::zv1::client::{
    zwp_keyboard_shortcuts_inhibit_manager_v1::ZwpKeyboardShortcutsInhibitManagerV1 as Manager,
    zwp_keyboard_shortcuts_inhibitor_v1::{self, ZwpKeyboardShortcutsInhibitorV1 as Inhibitor},
};

#[derive(Default)]
struct State {
    active: bool,
}
impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for State {
    fn event(
        _: &mut Self,
        _: &wl_registry::WlRegistry,
        _: wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}
delegate_noop!(State: ignore wl_seat::WlSeat);
delegate_noop!(State: ignore Manager);
impl Dispatch<Inhibitor, ()> for State {
    fn event(
        state: &mut Self,
        _: &Inhibitor,
        event: zwp_keyboard_shortcuts_inhibitor_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            zwp_keyboard_shortcuts_inhibitor_v1::Event::Active => state.active = true,
            zwp_keyboard_shortcuts_inhibitor_v1::Event::Inactive => state.active = false,
            _ => {}
        }
    }
}

pub struct ShortcutInhibitor {
    connection: Connection,
    queue: EventQueue<State>,
    state: State,
    inhibitor: Inhibitor,
    manager: Manager,
    seat: wl_seat::WlSeat,
}
impl ShortcutInhibitor {
    pub fn new(window: &gpui::Window) -> Result<Self> {
        let (RawDisplayHandle::Wayland(display), RawWindowHandle::Wayland(surface)) = (
            HasDisplayHandle::display_handle(window)
                .map_err(|e| anyhow::anyhow!("{e}"))?
                .as_raw(),
            HasWindowHandle::window_handle(window)
                .map_err(|e| anyhow::anyhow!("{e}"))?
                .as_raw(),
        ) else {
            bail!("当前窗口不支持 Wayland 快捷键接管");
        };
        // GPUI supplies live libwayland pointers. The guest backend never closes
        // its display or takes ownership of GPUI's surface. This guard stays in
        // the window's root entity, and is dropped when capture ends or the window closes.
        // The compositor deactivates it automatically while the window loses focus.
        let backend = unsafe {
            wayland_backend::client::Backend::from_foreign_display(display.display.as_ptr().cast())
        };
        let connection = Connection::from_backend(backend);
        let (globals, mut queue) = registry_queue_init::<State>(&connection)?;
        let handle = queue.handle();
        let seat: wl_seat::WlSeat = globals.bind(&handle, 1..=5, ())?;
        let manager: Manager = globals
            .bind(&handle, 1..=1, ())
            .context("桌面不支持快捷键接管协议")?;
        // from_ptr borrows the existing proxy identity; no assign/destroy on it.
        let id = unsafe {
            wayland_backend::client::ObjectId::from_ptr(
                wl_surface::WlSurface::interface(),
                surface.surface.as_ptr().cast(),
            )
        }?;
        let surface = wl_surface::WlSurface::from_id(&connection, id)?;
        let inhibitor = manager.inhibit_shortcuts(&surface, &seat, &handle, ());
        let mut state = State::default();
        queue.roundtrip(&mut state)?;
        Ok(Self {
            connection,
            queue,
            state,
            inhibitor,
            manager,
            seat,
        })
    }
    pub fn active(&mut self) -> bool {
        let _ = self.queue.dispatch_pending(&mut self.state);
        self.state.active
    }
}
impl Drop for ShortcutInhibitor {
    fn drop(&mut self) {
        self.inhibitor.destroy();
        self.manager.destroy();
        if self.seat.version() >= 5 {
            self.seat.release();
        }
        let _ = self.connection.flush();
    }
}
