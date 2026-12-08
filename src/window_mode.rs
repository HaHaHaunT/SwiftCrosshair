//! Reversible window-manager changes only. Never changes the game's renderer.
use windows_sys::Win32::{
    Foundation::*, Graphics::Gdi::*, System::Threading::*, UI::WindowsAndMessaging::*,
};

const MARKER: &str = "SwiftCrosshair.BorderlessSession";
static NEXT_ID: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(1);

fn borderless_style(style: u32) -> u32 {
    style & !(WS_CAPTION | WS_THICKFRAME | WS_MINIMIZEBOX | WS_MAXIMIZEBOX)
}
fn borderless_ex_style(style: u32) -> u32 {
    style & !(WS_EX_WINDOWEDGE | WS_EX_CLIENTEDGE | WS_EX_DLGMODALFRAME | WS_EX_STATICEDGE)
}
fn error(action: &str) -> String {
    format!("{action}: {}", std::io::Error::last_os_error())
}
unsafe fn set_style(hwnd: HWND, index: i32, value: u32) -> Result<(), String> {
    unsafe {
        SetLastError(0);
        if SetWindowLongPtrW(hwnd, index, value as isize) == 0 && GetLastError() != 0 {
            Err(error("Windows не разрешила изменить оформление окна"))
        } else {
            Ok(())
        }
    }
}

pub struct Borderless {
    hwnd: HWND,
    pid: u32,
    id: usize,
    style: u32,
    ex_style: u32,
    placement: WINDOWPLACEMENT,
    rect: RECT,
    pub path: String,
}
impl Borderless {
    pub fn apply(path: &str) -> Result<Self, String> {
        struct Find<'a> {
            path: &'a str,
            windows: Vec<HWND>,
        }
        unsafe extern "system" fn find(hwnd: HWND, data: LPARAM) -> i32 {
            unsafe {
                let out = &mut *(data as *mut Find<'_>);
                let mut pid = 0;
                GetWindowThreadProcessId(hwnd, &mut pid);
                if pid != GetCurrentProcessId()
                    && hwnd != GetShellWindow()
                    && hwnd != GetDesktopWindow()
                    && IsWindowVisible(hwnd) != 0
                    && GetWindow(hwnd, GW_OWNER).is_null()
                    && GetWindowLongW(hwnd, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW == 0
                    && crate::native::process_path(pid)
                        .is_some_and(|p| p.eq_ignore_ascii_case(out.path))
                {
                    out.windows.push(hwnd);
                }
                1
            }
        }
        let mut out = Find {
            path,
            windows: vec![],
        };
        unsafe {
            EnumWindows(Some(find), &mut out as *mut _ as isize);
        }
        match out.windows.as_slice() {
            [hwnd] => unsafe { Self::apply_window(*hwnd, path.into()) },
            [] => Err(
                "Окно игры не найдено. Запустите игру и выберите в ней обычный оконный режим."
                    .into(),
            ),
            _ => {
                Err("У приложения несколько окон. Закройте дополнительные окна и повторите.".into())
            }
        }
    }
    unsafe fn apply_window(hwnd: HWND, path: String) -> Result<Self, String> {
        unsafe {
            if IsHungAppWindow(hwnd) != 0 || IsIconic(hwnd) != 0 {
                return Err("Сначала восстановите окно игры и дождитесь её отклика.".into());
            }
            let style = GetWindowLongW(hwnd, GWL_STYLE) as u32;
            if style & WS_CAPTION != WS_CAPTION || style & WS_CHILD != 0 {
                return Err("Сначала выберите в самой игре обычный оконный режим. Эта кнопка разворачивает его без рамки на весь монитор.".into());
            }
            let mut placement: WINDOWPLACEMENT = std::mem::zeroed();
            placement.length = std::mem::size_of::<WINDOWPLACEMENT>() as u32;
            let mut rect: RECT = std::mem::zeroed();
            let mut monitor: MONITORINFO = std::mem::zeroed();
            monitor.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
            if GetWindowPlacement(hwnd, &mut placement) == 0
                || GetWindowRect(hwnd, &mut rect) == 0
                || GetMonitorInfoW(
                    MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST),
                    &mut monitor,
                ) == 0
            {
                return Err(error("Не удалось определить положение окна и монитор"));
            }
            let mut pid = 0;
            GetWindowThreadProcessId(hwnd, &mut pid);
            let id = NEXT_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            let marker = crate::native::wide(MARKER);
            if !GetPropW(hwnd, marker.as_ptr()).is_null() {
                return Err("Это окно уже развёрнуто SwiftCrosshair.".into());
            }
            if SetPropW(hwnd, marker.as_ptr(), id as HANDLE) == 0 {
                return Err(error("Не удалось сохранить маркер восстановления окна"));
            }
            let mut session = Self {
                hwnd,
                pid,
                id,
                style,
                ex_style: GetWindowLongW(hwnd, GWL_EXSTYLE) as u32,
                placement,
                rect,
                path,
            };
            let result = (|| {
                // Clear maximized state before changing frame metrics; restore
                // WINDOWPLACEMENT on exit, including an original maximized state.
                if IsZoomed(hwnd) != 0 {
                    ShowWindow(hwnd, SW_RESTORE);
                }
                set_style(
                    hwnd,
                    GWL_STYLE,
                    borderless_style(GetWindowLongW(hwnd, GWL_STYLE) as u32),
                )?;
                set_style(hwnd, GWL_EXSTYLE, borderless_ex_style(session.ex_style))?;
                let r = monitor.rcMonitor;
                if SetWindowPos(
                    hwnd,
                    HWND_NOTOPMOST,
                    r.left,
                    r.top,
                    r.right - r.left,
                    r.bottom - r.top,
                    SWP_FRAMECHANGED | SWP_NOACTIVATE | SWP_NOOWNERZORDER,
                ) == 0
                {
                    return Err(error("Не удалось развернуть окно"));
                }
                let mut client: RECT = std::mem::zeroed();
                let mut origin = POINT { x: 0, y: 0 };
                if GetClientRect(hwnd, &mut client) == 0
                    || ClientToScreen(hwnd, &mut origin) == 0
                    || (origin.x, origin.y, client.right, client.bottom)
                        != (r.left, r.top, r.right - r.left, r.bottom - r.top)
                {
                    return Err("Игра ограничила размер окна. Разворачивание отменено; исходное окно восстановлено.".into());
                }
                Ok(())
            })();
            if let Err(e) = result {
                return match session.restore() {
                    Ok(()) => Err(e),
                    Err(restore) => Err(format!("{e}\n{restore}")),
                };
            }
            Ok(session)
        }
    }
    pub fn alive(&self) -> bool {
        unsafe {
            let mut pid = 0;
            GetWindowThreadProcessId(self.hwnd, &mut pid);
            pid == self.pid
                && GetPropW(self.hwnd, crate::native::wide(MARKER).as_ptr()) == self.id as HANDLE
        }
    }
    pub fn restore(&mut self) -> Result<(), String> {
        if !self.alive() {
            return Ok(());
        }
        unsafe {
            set_style(self.hwnd, GWL_STYLE, self.style)?;
            set_style(self.hwnd, GWL_EXSTYLE, self.ex_style)?;
            let r = self.rect;
            if SetWindowPos(
                self.hwnd,
                if self.ex_style & WS_EX_TOPMOST != 0 {
                    HWND_TOPMOST
                } else {
                    HWND_NOTOPMOST
                },
                r.left,
                r.top,
                r.right - r.left,
                r.bottom - r.top,
                SWP_NOACTIVATE | SWP_NOOWNERZORDER | SWP_FRAMECHANGED,
            ) == 0
                || SetWindowPlacement(self.hwnd, &self.placement) == 0
            {
                return Err(error("Не удалось восстановить исходное окно игры"));
            }
            RemovePropW(self.hwnd, crate::native::wide(MARKER).as_ptr());
            Ok(())
        }
    }
}
impl Drop for Borderless {
    fn drop(&mut self) {
        let _ = self.restore();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn style_masks_preserve_rendering_and_input_flags() {
        let style = WS_OVERLAPPEDWINDOW | WS_VISIBLE | WS_CLIPCHILDREN | WS_CLIPSIBLINGS;
        assert_eq!(
            borderless_style(style)
                & (WS_CAPTION | WS_THICKFRAME | WS_MINIMIZEBOX | WS_MAXIMIZEBOX),
            0
        );
        assert_eq!(
            borderless_style(style) & (WS_VISIBLE | WS_CLIPCHILDREN | WS_CLIPSIBLINGS),
            WS_VISIBLE | WS_CLIPCHILDREN | WS_CLIPSIBLINGS
        );
        assert_eq!(
            borderless_ex_style(WS_EX_APPWINDOW | WS_EX_WINDOWEDGE | WS_EX_CLIENTEDGE),
            WS_EX_APPWINDOW
        );
    }
    #[test]
    #[ignore = "Creates and resizes a temporary window on the interactive desktop"]
    fn borderless_restore_contract() {
        unsafe {
            let hwnd = CreateWindowExW(
                WS_EX_APPWINDOW | WS_EX_WINDOWEDGE,
                crate::native::wide("STATIC").as_ptr(),
                crate::native::wide("SwiftCrosshair window-mode test").as_ptr(),
                WS_OVERLAPPEDWINDOW | WS_VISIBLE,
                80,
                90,
                500,
                300,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null(),
            );
            assert!(!hwnd.is_null());
            let original_style = GetWindowLongW(hwnd, GWL_STYLE);
            let mut original: RECT = std::mem::zeroed();
            GetWindowRect(hwnd, &mut original);
            let mut session = Borderless::apply_window(hwnd, "test".into()).unwrap();
            assert!(session.alive());
            assert_eq!(GetWindowLongW(hwnd, GWL_STYLE) as u32 & WS_CAPTION, 0);
            session.restore().unwrap();
            assert!(!session.alive());
            assert_eq!(GetWindowLongW(hwnd, GWL_STYLE), original_style);
            let mut restored: RECT = std::mem::zeroed();
            GetWindowRect(hwnd, &mut restored);
            assert_eq!(
                (restored.left, restored.top, restored.right, restored.bottom),
                (original.left, original.top, original.right, original.bottom)
            );
            // Drop restores a maximized window as well as a normal rectangle.
            ShowWindow(hwnd, SW_MAXIMIZE);
            assert_ne!(IsZoomed(hwnd), 0);
            let session = Borderless::apply_window(hwnd, "test".into()).unwrap();
            assert_eq!(IsZoomed(hwnd), 0);
            drop(session);
            assert_ne!(IsZoomed(hwnd), 0);
            ShowWindow(hwnd, SW_RESTORE);
            // A destroyed/reused handle must never restore a different window.
            let session = Borderless::apply_window(hwnd, "test".into()).unwrap();
            DestroyWindow(hwnd);
            assert!(!session.alive());
            drop(session);

            // A game that refuses the requested size must retain its old frame.
            unsafe extern "system" fn limited(
                hwnd: HWND,
                msg: u32,
                w: WPARAM,
                l: LPARAM,
            ) -> LRESULT {
                unsafe {
                    if msg == WM_WINDOWPOSCHANGING {
                        let pos = &mut *(l as *mut WINDOWPOS);
                        pos.cx = pos.cx.min(600);
                        pos.cy = pos.cy.min(400);
                    }
                    DefWindowProcW(hwnd, msg, w, l)
                }
            }
            let name = crate::native::wide("SwiftCrosshair limited-window test");
            let module =
                windows_sys::Win32::System::LibraryLoader::GetModuleHandleW(std::ptr::null());
            let class = WNDCLASSW {
                lpfnWndProc: Some(limited),
                hInstance: module,
                lpszClassName: name.as_ptr(),
                ..std::mem::zeroed()
            };
            assert_ne!(RegisterClassW(&class), 0);
            let limited_window = CreateWindowExW(
                0,
                name.as_ptr(),
                name.as_ptr(),
                WS_OVERLAPPEDWINDOW | WS_VISIBLE,
                100,
                100,
                500,
                300,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                module,
                std::ptr::null(),
            );
            assert!(!limited_window.is_null());
            let style = GetWindowLongW(limited_window, GWL_STYLE);
            assert!(Borderless::apply_window(limited_window, "test".into()).is_err());
            assert_eq!(GetWindowLongW(limited_window, GWL_STYLE), style);
            assert!(GetPropW(limited_window, crate::native::wide(MARKER).as_ptr()).is_null());
            DestroyWindow(limited_window);
            UnregisterClassW(name.as_ptr(), module);
        }
    }
}
