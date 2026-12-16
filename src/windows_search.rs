//! Native Windows search window. The catalog and matching rules are shared with Linux.
use crate::{
    catalog::{Catalog, Shortcut},
    presentation::display_row,
    search,
};
use anyhow::{Result, bail};
use std::{cell::RefCell, ptr::null_mut};
use windows_sys::{
    Win32::{
        Foundation::*,
        System::LibraryLoader::GetModuleHandleW,
        UI::{Input::KeyboardAndMouse::SetFocus, WindowsAndMessaging::*},
    },
    core::w,
};

thread_local! { static ENTRIES: RefCell<Vec<Shortcut>> = const { RefCell::new(Vec::new()) }; }
fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(Some(0)).collect()
}

unsafe fn refresh(window: HWND) {
    unsafe {
        let edit = GetDlgItem(window, 1);
        let list = GetDlgItem(window, 2);
        if edit.is_null() || list.is_null() {
            return;
        }
        let mut buffer = vec![0; GetWindowTextLengthW(edit) as usize + 1];
        let len = GetWindowTextW(edit, buffer.as_mut_ptr(), buffer.len() as i32);
        let query = String::from_utf16_lossy(&buffer[..len as usize]);
        SendMessageW(list, LB_RESETCONTENT, 0, 0);
        ENTRIES.with_borrow(|entries| {
            for shortcut in entries
                .iter()
                .filter(|entry| search::matches(entry, &query))
            {
                let row = display_row(shortcut.clone());
                let line = wide(&format!(
                    "{}    |    {}    |    {}",
                    row.keys, row.action, row.target
                ));
                SendMessageW(list, LB_ADDSTRING, 0, line.as_ptr() as isize);
            }
        });
    }
}

unsafe extern "system" fn events(window: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            WM_COMMAND if wp & 0xffff == 1 && wp >> 16 == EN_CHANGE as usize => {
                refresh(window);
                0
            }
            WM_SIZE => {
                let width = (lp & 0xffff) as i32;
                let height = ((lp >> 16) & 0xffff) as i32;
                MoveWindow(GetDlgItem(window, 1), 12, 12, (width - 24).max(1), 30, 1);
                MoveWindow(
                    GetDlgItem(window, 2),
                    12,
                    52,
                    (width - 24).max(1),
                    (height - 64).max(1),
                    1,
                );
                0
            }
            WM_DESTROY => {
                PostQuitMessage(0);
                0
            }
            _ => DefWindowProcW(window, msg, wp, lp),
        }
    }
}

pub fn run(catalog: Catalog, query: &str, record: bool, toggle: bool) -> Result<()> {
    if record || toggle {
        bail!("Key recording and global toggling currently require Linux");
    }
    ENTRIES.with(|entries| entries.replace(catalog.all()));
    unsafe {
        let instance = GetModuleHandleW(std::ptr::null());
        let class = w!("WhyNoMeSearch");
        let window_class = WNDCLASSW {
            lpfnWndProc: Some(events),
            hInstance: instance,
            lpszClassName: class,
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            hbrBackground: (windows_sys::Win32::Graphics::Gdi::COLOR_WINDOW + 1) as _,
            ..Default::default()
        };
        if RegisterClassW(&window_class) == 0 {
            return Err(std::io::Error::last_os_error().into());
        }
        let window = CreateWindowExW(
            0,
            class,
            w!("WhyNoMe · Shortcut search / 快捷键查询"),
            WS_OVERLAPPEDWINDOW,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            900,
            560,
            null_mut(),
            null_mut(),
            instance,
            std::ptr::null(),
        );
        if window.is_null() {
            return Err(std::io::Error::last_os_error().into());
        }
        let edit = CreateWindowExW(
            WS_EX_CLIENTEDGE,
            w!("EDIT"),
            wide(query).as_ptr(),
            WS_CHILD | WS_VISIBLE | ES_AUTOHSCROLL as u32,
            12,
            12,
            850,
            30,
            window,
            1 as _,
            instance,
            std::ptr::null(),
        );
        let list = CreateWindowExW(
            WS_EX_CLIENTEDGE,
            w!("LISTBOX"),
            w!(""),
            WS_CHILD | WS_VISIBLE | WS_VSCROLL | LBS_NOINTEGRALHEIGHT as u32,
            12,
            52,
            850,
            440,
            window,
            2 as _,
            instance,
            std::ptr::null(),
        );
        if edit.is_null() || list.is_null() {
            return Err(std::io::Error::last_os_error().into());
        }
        refresh(window);
        ShowWindow(window, SW_SHOW);
        SetFocus(edit);
        let mut message = MSG::default();
        loop {
            match GetMessageW(&mut message, null_mut(), 0, 0) {
                -1 => return Err(std::io::Error::last_os_error().into()),
                0 => return Ok(()),
                _ => {
                    TranslateMessage(&message);
                    DispatchMessageW(&message);
                }
            }
        }
    }
}
