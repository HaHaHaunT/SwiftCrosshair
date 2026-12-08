//! Win32 owns a blocking message loop. No frame timer and no process polling.
use crate::{
    model::{CenterMode, Config, MonitorMode},
    render::{self, Frame},
};
use eframe::egui;
use std::{
    cell::RefCell,
    collections::VecDeque,
    path::Path,
    sync::{Arc, Mutex, mpsc},
    thread,
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    System::{LibraryLoader::*, Registry::*, Threading::*},
    UI::{
        Accessibility::*, HiDpi::*, Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*,
    },
};
use windows_sys::core::BOOL;

const UPDATE: u32 = WM_APP + 1;
const TRAY: u32 = WM_APP + 2;
const WINDOW_MODE: u32 = WM_APP + 3;
enum WindowCommand {
    Borderless(String),
    Restore,
}
pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}
fn string(s: &[u16]) -> String {
    String::from_utf16_lossy(&s[..s.iter().position(|v| *v == 0).unwrap_or(s.len())])
}
#[derive(Clone, Debug, PartialEq)]
pub struct Monitor {
    pub device: String,
    pub name: String,
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub hz: u32,
    pub dpi: u32,
    pub primary: bool,
}
impl Monitor {
    pub fn center(&self) -> (i32, i32) {
        (self.x + self.width / 2, self.y + self.height / 2)
    }
}
#[derive(Clone, Debug)]
pub enum Event {
    Toggle,
    Open,
    Next,
    Previous,
    Compact,
    Settings,
    Monitor(MonitorMode),
    AdjustScale(f32),
    AdjustOpacity(f32),
    Select(u64),
    Quit,
    Error(String),
    HotkeysRejected(Vec<String>, String),
    Notice(String),
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum OverlayStatus {
    Active,
    #[default]
    UserHidden,
    Waiting,
    AppNotAllowed,
    MonitorMissing,
    AppHidden,
}
impl OverlayStatus {
    pub fn label(self) -> &'static str {
        match self {
            Self::Active => "Активен",
            Self::UserHidden => "Скрыт пользователем",
            Self::Waiting => "Ожидание запуска приложения",
            Self::AppNotAllowed => "Активное приложение не входит в разрешённый список",
            Self::MonitorMissing => "Выбранный монитор недоступен — используется основной",
            Self::AppHidden => "Скрыт правилом приложения",
        }
    }
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Snapshot {
    pub status: OverlayStatus,
    pub foreground: String,
    pub monitor: String,
    pub width: i32,
    pub height: i32,
    pub dpi: u32,
    pub hotkeys_ok: bool,
}
struct Shared {
    config: Config,
    events: VecDeque<Event>,
    monitors: Vec<Monitor>,
    ctx: egui::Context,
    snapshot: Snapshot,
    uploads: u64,
    window_commands: VecDeque<WindowCommand>,
    borderless_path: Option<String>,
}
pub struct Native {
    hwnd: usize,
    shared: Arc<Mutex<Shared>>,
    join: Option<thread::JoinHandle<()>>,
}
impl Native {
    pub fn start(ctx: egui::Context, config: Config) -> Result<Self, String> {
        let shared = Arc::new(Mutex::new(Shared {
            config,
            events: VecDeque::new(),
            monitors: vec![],
            ctx,
            snapshot: Snapshot {
                dpi: 96,
                ..Default::default()
            },
            uploads: 0,
            window_commands: VecDeque::new(),
            borderless_path: None,
        }));
        let s = shared.clone();
        let (tx, rx) = mpsc::channel();
        let join = thread::spawn(move || unsafe { run(s, tx) });
        let hwnd = rx.recv().map_err(|e| e.to_string())??;
        Ok(Self {
            hwnd,
            shared,
            join: Some(join),
        })
    }
    pub fn update(&self, c: &Config) {
        self.shared.lock().unwrap().config = c.clone();
        unsafe {
            PostMessageW(self.hwnd as HWND, UPDATE, 0, 0);
        }
    }
    pub fn events(&self) -> Vec<Event> {
        self.shared.lock().unwrap().events.drain(..).collect()
    }
    pub fn retry_hotkeys(&self) {
        unsafe {
            PostMessageW(self.hwnd as HWND, UPDATE, 1, 0);
        }
    }
    pub fn monitors(&self) -> Vec<Monitor> {
        self.shared.lock().unwrap().monitors.clone()
    }
    pub fn snapshot(&self) -> Snapshot {
        self.shared.lock().unwrap().snapshot.clone()
    }
    pub fn uploads(&self) -> u64 {
        self.shared.lock().unwrap().uploads
    }
    pub fn borderless_path(&self) -> Option<String> {
        self.shared.lock().unwrap().borderless_path.clone()
    }
    pub fn borderless(&self, path: String) {
        self.window_command(WindowCommand::Borderless(path));
    }
    pub fn restore_game_window(&self) {
        self.window_command(WindowCommand::Restore);
    }
    fn window_command(&self, command: WindowCommand) {
        self.shared
            .lock()
            .unwrap()
            .window_commands
            .push_back(command);
        unsafe {
            PostMessageW(self.hwnd as HWND, WINDOW_MODE, 0, 0);
        }
    }
}
impl Drop for Native {
    fn drop(&mut self) {
        unsafe {
            PostMessageW(self.hwnd as HWND, WM_CLOSE, 0, 0);
        }
        if let Some(j) = self.join.take() {
            let _ = j.join();
        }
    }
}
pub struct Instance(HANDLE);
impl Instance {
    pub fn acquire() -> Option<Self> {
        unsafe {
            let h = CreateMutexW(
                std::ptr::null(),
                0,
                wide("Local\\SwiftCrosshair-0.1").as_ptr(),
            );
            if h.is_null() {
                return None;
            }
            if GetLastError() == ERROR_ALREADY_EXISTS {
                CloseHandle(h);
                let w = FindWindowW(wide("SwiftCrosshairHost").as_ptr(), std::ptr::null());
                if !w.is_null() {
                    PostMessageW(w, TRAY, 0, WM_LBUTTONDBLCLK as isize);
                }
                None
            } else {
                Some(Self(h))
            }
        }
    }
}
impl Drop for Instance {
    fn drop(&mut self) {
        unsafe {
            CloseHandle(self.0);
        }
    }
}

thread_local! {static RUNTIME:RefCell<Option<Runtime>>=const{RefCell::new(None)};}
struct Runtime {
    hwnd: HWND,
    shared: Arc<Mutex<Shared>>,
    windows: Vec<HWND>,
    frame: Option<Frame>,
    last_profile: Option<crate::model::Profile>,
    hotkeys: Vec<String>,
    attempted_hotkeys: Vec<String>,
    icon: HICON,
    taskbar: u32,
    hook: HWINEVENTHOOK,
    location_hook: HWINEVENTHOOK,
    lifecycle_hook: HWINEVENTHOOK,
    running_dirty: bool,
    placements: Vec<(i32, i32)>,
    last_foreground: String,
    running: Vec<String>,
    hotkeys_ok: bool,
    borderless: Option<crate::window_mode::Borderless>,
}
impl Runtime {
    fn event(&self, event: Event) {
        let mut s = self.shared.lock().unwrap();
        s.events.push_back(event);
        s.ctx.request_repaint();
    }
    unsafe fn refresh(&mut self) {
        unsafe {
            if self.borderless.as_ref().is_some_and(|s| !s.alive()) {
                self.borderless = None;
                self.shared.lock().unwrap().borderless_path = None;
                self.shared.lock().unwrap().ctx.request_repaint();
            }
            let c = self.shared.lock().unwrap().config.clone();
            if c.hotkeys != self.attempted_hotkeys {
                self.attempted_hotkeys = c.hotkeys.to_vec();
                self.register_hotkeys(&c.hotkeys);
            }
            let monitors = enumerate_monitors();
            {
                let mut s = self.shared.lock().unwrap();
                if s.monitors != monitors {
                    s.monitors = monitors.clone();
                    s.ctx.request_repaint();
                }
            }
            let path = foreground_path();
            if self.last_foreground != path || self.running_dirty {
                self.running = running_apps();
                self.last_foreground = path.clone();
                self.running_dirty = false;
            }
            let rule = c.apps.iter().find(|r| r.path.eq_ignore_ascii_case(&path));
            let mode = rule.and_then(|r| r.monitor.as_ref()).unwrap_or(&c.monitor);
            let targets = select_monitors(&monitors, mode, foreground_monitor());
            let missing = targets.is_empty()
                || matches!(mode,MonitorMode::Device(d)if !monitors.iter().any(|m|&m.device==d));
            let effective = c.effective(&path);
            let status = if !c.enabled {
                OverlayStatus::UserHidden
            } else if rule.is_some_and(|r| !r.show) {
                OverlayStatus::AppHidden
            } else if effective.is_none() {
                if c.app_mode == crate::model::AppMode::Include
                    && !c
                        .apps
                        .iter()
                        .any(|r| self.running.iter().any(|p| p.eq_ignore_ascii_case(&r.path)))
                {
                    OverlayStatus::Waiting
                } else {
                    OverlayStatus::AppNotAllowed
                }
            } else if missing {
                OverlayStatus::MonitorMissing
            } else {
                OverlayStatus::Active
            };
            let m = targets.first();
            let snapshot = Snapshot {
                status,
                foreground: std::path::Path::new(&path)
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .to_string(),
                monitor: m.map(|m| m.device.clone()).unwrap_or_default(),
                width: m.map(|m| m.width).unwrap_or(0),
                height: m.map(|m| m.height).unwrap_or(0),
                dpi: m.map(|m| m.dpi).unwrap_or(96),
                hotkeys_ok: self.hotkeys_ok,
            };
            {
                let mut s = self.shared.lock().unwrap();
                if s.snapshot != snapshot {
                    s.snapshot = snapshot;
                    s.ctx.request_repaint();
                }
            }
            if missing {
                for w in &self.windows {
                    ShowWindow(*w, SW_HIDE);
                }
                return;
            }
            let Some(original) = effective else {
                for w in &self.windows {
                    ShowWindow(*w, SW_HIDE);
                }
                return;
            };
            let mut profile = original.clone();
            if let Some(r) = rule {
                profile.offset[0] += r.offset[0];
                profile.offset[1] += r.offset[1];
            }
            let profile = &profile;
            let changed = self
                .last_profile
                .as_ref()
                .is_none_or(|old| !render::visual_eq(old, profile));
            if changed {
                self.frame = Some(render::render(profile));
            }
            self.last_profile = Some(profile.clone());
            let Some(frame) = &self.frame else {
                return;
            };
            let targets: Vec<_> = if c.center == CenterMode::Screen {
                targets
            } else {
                targets.into_iter().take(1).collect()
            };
            while self.windows.len() < targets.len() {
                let w = CreateWindowExW(
                    WS_EX_LAYERED
                        | WS_EX_TRANSPARENT
                        | WS_EX_TOPMOST
                        | WS_EX_NOACTIVATE
                        | WS_EX_TOOLWINDOW,
                    wide("SwiftCrosshairOverlay").as_ptr(),
                    wide("SwiftCrosshair Overlay").as_ptr(),
                    WS_POPUP,
                    0,
                    0,
                    1,
                    1,
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    GetModuleHandleW(std::ptr::null()),
                    std::ptr::null(),
                );
                if w.is_null() {
                    self.event(Event::Error(format!(
                        "Не удалось создать оверлей: {}",
                        std::io::Error::last_os_error()
                    )));
                    return;
                }
                self.windows.push(w);
            }
            for (i, w) in self.windows.iter().enumerate() {
                if let Some(m) = targets.get(i) {
                    let (cx, cy) =
                        center_for(c.center, m.center(), client_center(), c.manual_position);
                    if changed || self.placements.get(i) != Some(&(cx, cy)) {
                        if let Err(e) = paint_layer(*w, frame, cx + frame.dx, cy + frame.dy) {
                            self.event(Event::Error(e));
                        } else {
                            self.shared.lock().unwrap().uploads += 1;
                        }
                    }
                    SetWindowPos(
                        *w,
                        HWND_TOPMOST,
                        cx + frame.dx,
                        cy + frame.dy,
                        frame.width,
                        frame.height,
                        SWP_NOACTIVATE | SWP_SHOWWINDOW,
                    );
                } else {
                    ShowWindow(*w, SW_HIDE);
                }
            }
            self.placements = targets
                .iter()
                .map(|m| center_for(c.center, m.center(), client_center(), c.manual_position))
                .collect();
        }
    }
    unsafe fn register_hotkeys(&mut self, keys: &[String]) {
        unsafe {
            let parsed: Result<Vec<_>, _> = keys.iter().map(|k| parse_hotkey(k)).collect();
            let parsed = match parsed {
                Ok(p) => p,
                Err(e) => {
                    self.event(Event::HotkeysRejected(self.hotkeys.to_vec(), e));
                    return;
                }
            };
            let mut unique = std::collections::HashSet::new();
            if parsed.iter().any(|k| !unique.insert(*k)) {
                self.event(Event::HotkeysRejected(
                    self.hotkeys.to_vec(),
                    "Сочетания не должны совпадать".into(),
                ));
                return;
            }
            for i in 0..crate::model::HOTKEY_COUNT as i32 {
                UnregisterHotKey(self.hwnd, i);
            }
            let mut error = None;
            for (i, (mods, key)) in parsed.iter().enumerate() {
                if RegisterHotKey(self.hwnd, i as i32, *mods | MOD_NOREPEAT, *key) == 0 {
                    error = Some(format!(
                        "Горячая клавиша {} занята другой программой",
                        keys[i]
                    ));
                }
            }
            if let Some(e) = error {
                self.hotkeys_ok = false;
                // At startup a conflicting newly added shortcut must not disable
                // the existing shortcuts that Windows registered successfully.
                if self.hotkeys.iter().all(String::is_empty) {
                    self.hotkeys = keys.to_vec();
                    self.event(Event::Error(e));
                    return;
                }
                for i in 0..crate::model::HOTKEY_COUNT as i32 {
                    UnregisterHotKey(self.hwnd, i);
                }
                for (i, key) in self.hotkeys.iter().enumerate() {
                    if let Ok((mods, vk)) = parse_hotkey(key) {
                        RegisterHotKey(self.hwnd, i as i32, mods | MOD_NOREPEAT, vk);
                    }
                }
                self.event(Event::HotkeysRejected(self.hotkeys.to_vec(), e));
            } else {
                self.hotkeys = keys.to_vec();
                self.hotkeys_ok = true;
            }
        }
    }
    unsafe fn tray(&self, op: u32) {
        unsafe {
            let mut n: NOTIFYICONDATAW = std::mem::zeroed();
            n.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
            n.hWnd = self.hwnd;
            n.uID = 1;
            n.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
            n.uCallbackMessage = TRAY;
            n.hIcon = self.icon;
            let t = wide("SwiftCrosshair — двойной щелчок: редактор");
            n.szTip[..t.len()].copy_from_slice(&t);
            Shell_NotifyIconW(op, &n);
        }
    }
    unsafe fn menu(&self) {
        unsafe {
            let c = self.shared.lock().unwrap().config.clone();
            let menu = CreatePopupMenu();
            AppendMenuW(
                menu,
                MF_STRING,
                1,
                wide(if c.enabled {
                    "Скрыть прицел"
                } else {
                    "Показать прицел"
                })
                .as_ptr(),
            );
            AppendMenuW(menu, MF_STRING, 2, wide("Открыть редактор").as_ptr());
            AppendMenuW(menu, MF_STRING, 4, wide("Компактный режим").as_ptr());
            AppendMenuW(menu, MF_STRING, 5, wide("Настройки").as_ptr());
            let snapshot = self.shared.lock().unwrap().snapshot.clone();
            AppendMenuW(
                menu,
                MF_STRING | MF_GRAYED,
                0,
                wide(snapshot.status.label()).as_ptr(),
            );
            AppendMenuW(menu, MF_SEPARATOR, 0, std::ptr::null());
            for (i, p) in c.profiles.iter().enumerate() {
                if !p.favorite {
                    continue;
                }
                AppendMenuW(
                    menu,
                    MF_STRING | if p.id == c.active { MF_CHECKED } else { 0 },
                    100 + i,
                    wide(&p.name).as_ptr(),
                );
            }
            let monitors = self.shared.lock().unwrap().monitors.clone();
            let sub = CreatePopupMenu();
            AppendMenuW(sub, MF_STRING, 11000, wide("Основной").as_ptr());
            AppendMenuW(sub, MF_STRING, 11001, wide("Активного окна").as_ptr());
            AppendMenuW(sub, MF_STRING, 11002, wide("Все мониторы").as_ptr());
            for (i, m) in monitors.iter().enumerate() {
                AppendMenuW(sub, MF_STRING, 10000 + i, wide(&m.device).as_ptr());
            }
            AppendMenuW(menu, MF_POPUP, sub as usize, wide("Монитор").as_ptr());
            AppendMenuW(menu, MF_SEPARATOR, 0, std::ptr::null());
            AppendMenuW(
                menu,
                MF_STRING,
                3,
                wide("Завершить SwiftCrosshair").as_ptr(),
            );
            let mut point: POINT = std::mem::zeroed();
            GetCursorPos(&mut point);
            SetForegroundWindow(self.hwnd);
            let cmd = TrackPopupMenu(
                menu,
                TPM_RETURNCMD | TPM_RIGHTBUTTON,
                point.x,
                point.y,
                0,
                self.hwnd,
                std::ptr::null(),
            );
            PostMessageW(self.hwnd, WM_NULL, 0, 0);
            DestroyMenu(menu);
            match cmd {
                1 => self.event(Event::Toggle),
                2 => self.event(Event::Open),
                3 => self.event(Event::Quit),
                4 => self.event(Event::Compact),
                5 => self.event(Event::Settings),
                11000 => self.event(Event::Monitor(MonitorMode::Primary)),
                11001 => self.event(Event::Monitor(MonitorMode::Foreground)),
                11002 => self.event(Event::Monitor(MonitorMode::All)),
                v if (10000..11000).contains(&v) => {
                    if let Some(m) = monitors.get((v - 10000) as usize) {
                        self.event(Event::Monitor(MonitorMode::Device(m.device.clone())));
                    }
                }
                v if v >= 100 => {
                    if let Some(p) = c.profiles.get((v - 100) as usize) {
                        self.event(Event::Select(p.id));
                    }
                }
                _ => {}
            }
        }
    }
}
unsafe extern "system" fn overlay_proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            WM_NCHITTEST => HTTRANSPARENT as LRESULT,
            WM_MOUSEACTIVATE => MA_NOACTIVATE as LRESULT,
            _ => DefWindowProcW(hwnd, msg, w, l),
        }
    }
}
unsafe extern "system" fn host_proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        if msg == WM_CLOSE {
            PostQuitMessage(0);
            return 0;
        }
        if msg == WINDOW_MODE {
            RUNTIME.with(|runtime| {
                if let Ok(mut runtime) = runtime.try_borrow_mut()
                    && let Some(r) = runtime.as_mut()
                {
                    let commands: Vec<_> =
                        r.shared.lock().unwrap().window_commands.drain(..).collect();
                    for command in commands {
                        let result = match command {
                            WindowCommand::Borderless(path) => {
                                if r.borderless.is_some() {
                                    Err("Сначала верните исходное окно текущей игры.".into())
                                } else {
                                    crate::window_mode::Borderless::apply(&path).map(|session| {
                                        r.shared.lock().unwrap().borderless_path =
                                            Some(session.path.clone());
                                        r.borderless = Some(session);
                                        "Игра развёрнута на весь монитор без рамки".into()
                                    })
                                }
                            }
                            WindowCommand::Restore => {
                                match r.borderless.as_mut().map(|s| s.restore()).transpose() {
                                    Ok(_) => {
                                        r.borderless = None;
                                        r.shared.lock().unwrap().borderless_path = None;
                                        Ok("Исходное окно игры восстановлено".into())
                                    }
                                    Err(e) => Err(e),
                                }
                            }
                        };
                        match result {
                            Ok(message) => r.event(Event::Notice(message)),
                            Err(e) => r.event(Event::Error(e)),
                        }
                    }
                    r.placements.clear();
                    r.refresh();
                }
            });
            return 0;
        }
        if matches!(
            msg,
            UPDATE | WM_DISPLAYCHANGE | WM_SETTINGCHANGE | WM_POWERBROADCAST | WM_DPICHANGED
        ) {
            RUNTIME.with(|r| {
                if let Ok(mut r) = r.try_borrow_mut()
                    && let Some(r) = r.as_mut()
                {
                    if msg == WM_POWERBROADCAST {
                        r.last_profile = None;
                    }
                    if msg == UPDATE && w == 1 {
                        r.attempted_hotkeys.clear();
                    }
                    r.refresh();
                }
            });
            return if msg == WM_POWERBROADCAST { 1 } else { 0 };
        }
        if msg == WM_HOTKEY {
            RUNTIME.with(|r| {
                if let Some(r) = r.borrow().as_ref() {
                    match w {
                        0 => r.event(Event::Toggle),
                        1 => r.event(Event::Open),
                        2 => r.event(Event::Next),
                        3 => r.event(Event::Previous),
                        4 => r.event(Event::AdjustScale(0.1)),
                        5 => r.event(Event::AdjustScale(-0.1)),
                        6 => r.event(Event::AdjustOpacity(0.05)),
                        7 => r.event(Event::AdjustOpacity(-0.05)),
                        8 => r.event(Event::Compact),
                        _ => {}
                    }
                }
            });
            return 0;
        }
        if msg == TRAY {
            RUNTIME.with(|r| {
                if let Some(r) = r.borrow().as_ref() {
                    match l as u32 {
                        WM_LBUTTONDBLCLK => r.event(Event::Open),
                        WM_RBUTTONUP | WM_CONTEXTMENU => r.menu(),
                        _ => {}
                    }
                }
            });
            return 0;
        }
        RUNTIME.with(|r| {
            if let Ok(r) = r.try_borrow()
                && let Some(r) = r.as_ref()
                && msg == r.taskbar
            {
                r.tray(NIM_ADD);
            }
        });
        DefWindowProcW(hwnd, msg, w, l)
    }
}
unsafe extern "system" fn foreground_event(
    _: HWINEVENTHOOK,
    event: u32,
    hwnd: HWND,
    object: i32,
    child: i32,
    _: u32,
    _: u32,
) {
    let lifecycle = (EVENT_OBJECT_DESTROY..=EVENT_OBJECT_HIDE).contains(&event);
    if lifecycle
        && (object != OBJID_WINDOW
            || child != 0
            || unsafe { GetWindowLongW(hwnd, GWL_STYLE) } as u32 & WS_CHILD != 0)
    {
        return;
    }
    if event == EVENT_OBJECT_LOCATIONCHANGE
        && (object != OBJID_WINDOW || hwnd != unsafe { GetForegroundWindow() })
    {
        return;
    }
    RUNTIME.with(|r| {
        if let Ok(mut r) = r.try_borrow_mut()
            && let Some(r) = r.as_mut()
        {
            if lifecycle {
                r.running_dirty = true;
            }
            unsafe {
                PostMessageW(r.hwnd, UPDATE, 0, 0);
            }
        }
    });
}
unsafe fn run(shared: Arc<Mutex<Shared>>, ready: mpsc::Sender<Result<usize, String>>) {
    unsafe {
        SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let h = GetModuleHandleW(std::ptr::null());
        for (name, proc) in [
            (
                "SwiftCrosshairHost",
                host_proc as unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT,
            ),
            ("SwiftCrosshairOverlay", overlay_proc),
        ] {
            let n = wide(name);
            let wc = WNDCLASSW {
                lpfnWndProc: Some(proc),
                hInstance: h,
                lpszClassName: n.as_ptr(),
                ..std::mem::zeroed()
            };
            RegisterClassW(&wc);
        }
        let hwnd = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            wide("SwiftCrosshairHost").as_ptr(),
            wide("SwiftCrosshair Host").as_ptr(),
            WS_POPUP,
            0,
            0,
            0,
            0,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            h,
            std::ptr::null(),
        );
        if hwnd.is_null() {
            let _ = ready.send(Err(std::io::Error::last_os_error().to_string()));
            return;
        }
        let ico = include_bytes!("../assets/app.ico");
        let off = LookupIconIdFromDirectoryEx(ico.as_ptr() as *mut u8, 1, 20, 20, LR_DEFAULTCOLOR);
        let icon = CreateIconFromResourceEx(
            ico.as_ptr().add(off as usize) as *mut u8,
            ico.len() as u32 - off as u32,
            1,
            0x00030000,
            20,
            20,
            LR_DEFAULTCOLOR,
        );
        let hook = SetWinEventHook(
            EVENT_SYSTEM_FOREGROUND,
            EVENT_SYSTEM_FOREGROUND,
            std::ptr::null_mut(),
            Some(foreground_event),
            0,
            0,
            WINEVENT_OUTOFCONTEXT,
        );
        let location_hook = SetWinEventHook(
            EVENT_OBJECT_LOCATIONCHANGE,
            EVENT_OBJECT_LOCATIONCHANGE,
            std::ptr::null_mut(),
            Some(foreground_event),
            0,
            0,
            WINEVENT_OUTOFCONTEXT,
        );
        let lifecycle_hook = SetWinEventHook(
            EVENT_OBJECT_DESTROY,
            EVENT_OBJECT_HIDE,
            std::ptr::null_mut(),
            Some(foreground_event),
            0,
            0,
            WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
        );
        let mut runtime = Runtime {
            hwnd,
            shared,
            windows: vec![],
            frame: None,
            last_profile: None,
            hotkeys: vec![String::new(); crate::model::HOTKEY_COUNT],
            attempted_hotkeys: vec![String::new(); crate::model::HOTKEY_COUNT],
            icon,
            taskbar: RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()),
            hook,
            location_hook,
            lifecycle_hook,
            running_dirty: true,
            placements: Vec::new(),
            last_foreground: String::new(),
            running: vec![],
            hotkeys_ok: false,
            borderless: None,
        };
        runtime.tray(NIM_ADD);
        runtime.refresh();
        RUNTIME.with(|r| *r.borrow_mut() = Some(runtime));
        let _ = ready.send(Ok(hwnd as usize));
        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        RUNTIME.with(|r| {
            if let Some(r) = r.borrow_mut().take() {
                r.tray(NIM_DELETE);
                UnhookWinEvent(r.hook);
                UnhookWinEvent(r.location_hook);
                UnhookWinEvent(r.lifecycle_hook);
                for i in 0..crate::model::HOTKEY_COUNT as i32 {
                    UnregisterHotKey(r.hwnd, i);
                }
                for w in r.windows {
                    DestroyWindow(w);
                }
                DestroyIcon(r.icon);
            }
        });
        DestroyWindow(hwnd);
    }
}
unsafe fn paint_layer(hwnd: HWND, f: &Frame, x: i32, y: i32) -> Result<(), String> {
    unsafe {
        let screen = GetDC(std::ptr::null_mut());
        let dc = CreateCompatibleDC(screen);
        let mut bits = std::ptr::null_mut();
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: f.width,
                biHeight: -f.height,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                ..std::mem::zeroed()
            },
            ..std::mem::zeroed()
        };
        let bitmap = CreateDIBSection(
            screen,
            &info,
            DIB_RGB_COLORS,
            &mut bits,
            std::ptr::null_mut(),
            0,
        );
        if bitmap.is_null() || bits.is_null() {
            DeleteDC(dc);
            ReleaseDC(std::ptr::null_mut(), screen);
            return Err("Не удалось выделить DIB оверлея".into());
        }
        let target = std::slice::from_raw_parts_mut(bits as *mut u8, f.rgba.len());
        for (s, d) in f
            .rgba
            .as_chunks::<4>()
            .0
            .iter()
            .zip(target.as_chunks_mut::<4>().0.iter_mut())
        {
            let a = s[3] as u32;
            d[0] = (s[2] as u32 * a / 255) as u8;
            d[1] = (s[1] as u32 * a / 255) as u8;
            d[2] = (s[0] as u32 * a / 255) as u8;
            d[3] = s[3];
        }
        let old = SelectObject(dc, bitmap);
        let dst = POINT { x, y };
        let src = POINT { x: 0, y: 0 };
        let size = SIZE {
            cx: f.width,
            cy: f.height,
        };
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        let ok = UpdateLayeredWindow(hwnd, screen, &dst, &size, dc, &src, 0, &blend, ULW_ALPHA);
        SelectObject(dc, old);
        DeleteObject(bitmap);
        DeleteDC(dc);
        ReleaseDC(std::ptr::null_mut(), screen);
        if ok == 0 {
            Err(std::io::Error::last_os_error().to_string())
        } else {
            Ok(())
        }
    }
}
pub fn enumerate_monitors() -> Vec<Monitor> {
    unsafe extern "system" fn callback(h: HMONITOR, _: HDC, _: *mut RECT, data: LPARAM) -> BOOL {
        unsafe {
            let out = &mut *(data as *mut Vec<Monitor>);
            let mut info: MONITORINFOEXW = std::mem::zeroed();
            info.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
            if GetMonitorInfoW(h, &mut info as *mut _ as *mut MONITORINFO) != 0 {
                let r = info.monitorInfo.rcMonitor;
                let mut dm: DEVMODEW = std::mem::zeroed();
                dm.dmSize = std::mem::size_of::<DEVMODEW>() as u16;
                EnumDisplaySettingsW(info.szDevice.as_ptr(), ENUM_CURRENT_SETTINGS, &mut dm);
                let mut dev: DISPLAY_DEVICEW = std::mem::zeroed();
                dev.cb = std::mem::size_of::<DISPLAY_DEVICEW>() as u32;
                EnumDisplayDevicesW(info.szDevice.as_ptr(), 0, &mut dev, 0);
                let (mut dx, mut dy) = (96, 96);
                GetDpiForMonitor(h, MDT_EFFECTIVE_DPI, &mut dx, &mut dy);
                out.push(Monitor {
                    device: string(&info.szDevice),
                    name: string(&dev.DeviceString),
                    x: r.left,
                    y: r.top,
                    width: r.right - r.left,
                    height: r.bottom - r.top,
                    hz: dm.dmDisplayFrequency,
                    dpi: dx,
                    primary: info.monitorInfo.dwFlags & MONITORINFOF_PRIMARY != 0,
                });
            }
            1
        }
    }
    let mut monitors = Vec::new();
    unsafe {
        EnumDisplayMonitors(
            std::ptr::null_mut(),
            std::ptr::null(),
            Some(callback),
            &mut monitors as *mut _ as isize,
        );
    }
    monitors
}
fn foreground_monitor() -> Option<String> {
    unsafe {
        let h = MonitorFromWindow(GetForegroundWindow(), MONITOR_DEFAULTTOPRIMARY);
        let mut i: MONITORINFOEXW = std::mem::zeroed();
        i.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
        if GetMonitorInfoW(h, &mut i as *mut _ as *mut MONITORINFO) != 0 {
            Some(string(&i.szDevice))
        } else {
            None
        }
    }
}
pub fn select_monitors<'a>(
    all: &'a [Monitor],
    mode: &MonitorMode,
    fg: Option<String>,
) -> Vec<&'a Monitor> {
    let primary = all.iter().find(|m| m.primary).or_else(|| all.first());
    let target = match mode {
        MonitorMode::All => return all.iter().collect(),
        MonitorMode::Device(d) => all.iter().find(|m| &m.device == d),
        MonitorMode::Foreground => fg.and_then(|d| all.iter().find(|m| m.device == d)),
        MonitorMode::Primary => primary,
    };
    target.or(primary).into_iter().collect()
}
pub(crate) fn process_path(pid: u32) -> Option<String> {
    unsafe {
        let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if p.is_null() {
            return None;
        }
        let mut b = vec![0u16; 32768];
        let mut len = b.len() as u32;
        let ok = QueryFullProcessImageNameW(p, 0, b.as_mut_ptr(), &mut len);
        CloseHandle(p);
        if ok != 0 {
            Some(String::from_utf16_lossy(&b[..len as usize]))
        } else {
            None
        }
    }
}
pub fn foreground_path() -> String {
    unsafe {
        let mut pid = 0;
        GetWindowThreadProcessId(GetForegroundWindow(), &mut pid);
        process_path(pid).unwrap_or_default()
    }
}
pub fn center_for(
    mode: CenterMode,
    screen: (i32, i32),
    client: Option<(i32, i32)>,
    manual: [i32; 2],
) -> (i32, i32) {
    match mode {
        CenterMode::Screen => screen,
        CenterMode::Client => client.unwrap_or(screen),
        CenterMode::Manual => (manual[0], manual[1]),
    }
}
fn client_center() -> Option<(i32, i32)> {
    unsafe {
        let h = GetForegroundWindow();
        if h.is_null() || IsIconic(h) != 0 {
            return None;
        }
        let mut rect: RECT = std::mem::zeroed();
        if GetClientRect(h, &mut rect) == 0 {
            return None;
        }
        let mut pt = POINT {
            x: (rect.right - rect.left) / 2,
            y: (rect.bottom - rect.top) / 2,
        };
        if ClientToScreen(h, &mut pt) == 0 {
            return None;
        }
        Some((pt.x, pt.y))
    }
}
pub fn application_icon(path: &str) -> Option<crate::model::Raster> {
    unsafe {
        let mut info: SHFILEINFOW = std::mem::zeroed();
        if SHGetFileInfoW(
            wide(path).as_ptr(),
            0,
            &mut info,
            std::mem::size_of::<SHFILEINFOW>() as u32,
            SHGFI_ICON | SHGFI_SMALLICON,
        ) == 0
        {
            return None;
        }
        let icon = info.hIcon;
        let mut ii: ICONINFO = std::mem::zeroed();
        if GetIconInfo(icon, &mut ii) == 0 {
            DestroyIcon(icon);
            return None;
        }
        let dc = GetDC(std::ptr::null_mut());
        let mut bitmap: BITMAP = std::mem::zeroed();
        GetObjectW(
            ii.hbmColor,
            std::mem::size_of::<BITMAP>() as i32,
            &mut bitmap as *mut _ as *mut _,
        );
        let w = bitmap.bmWidth;
        let h = bitmap.bmHeight;
        let mut out = None;
        if w > 0 && h > 0 && w <= 256 && h <= 256 {
            let mut rgba = vec![0u8; (w * h * 4) as usize];
            let mut bi: BITMAPINFO = std::mem::zeroed();
            bi.bmiHeader = BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                ..std::mem::zeroed()
            };
            if GetDIBits(
                dc,
                ii.hbmColor,
                0,
                h as u32,
                rgba.as_mut_ptr() as *mut _,
                &mut bi,
                DIB_RGB_COLORS,
            ) != 0
            {
                let opaque = rgba.as_chunks::<4>().0.iter().all(|p| p[3] == 0);
                for p in rgba.as_chunks_mut::<4>().0 {
                    p.swap(0, 2);
                    if opaque {
                        p[3] = 255;
                    } else if p[3] > 0 {
                        let a = p[3] as u32;
                        for c in &mut p[..3] {
                            *c = (*c as u32 * 255 / a).min(255) as u8;
                        }
                    }
                }
                out = Some(crate::model::Raster {
                    width: w as u32,
                    height: h as u32,
                    rgba,
                });
            }
        }
        ReleaseDC(std::ptr::null_mut(), dc);
        if !ii.hbmColor.is_null() {
            DeleteObject(ii.hbmColor);
        }
        if !ii.hbmMask.is_null() {
            DeleteObject(ii.hbmMask);
        }
        DestroyIcon(icon);
        out
    }
}
pub fn running_apps() -> Vec<String> {
    unsafe extern "system" fn callback(h: HWND, data: LPARAM) -> BOOL {
        unsafe {
            if IsWindowVisible(h) != 0 {
                let mut pid = 0;
                GetWindowThreadProcessId(h, &mut pid);
                if let Some(p) = process_path(pid) {
                    (*(data as *mut Vec<String>)).push(p);
                }
            }
            1
        }
    }
    let mut out: Vec<String> = Vec::new();
    unsafe {
        EnumWindows(Some(callback), &mut out as *mut _ as isize);
    }
    out.sort_by_key(|s| s.to_lowercase());
    out.dedup_by(|a, b| a.eq_ignore_ascii_case(b));
    out
}
pub fn parse_hotkey(s: &str) -> Result<(u32, u32), String> {
    let mut mods = 0;
    let mut key = None;
    for token in s.split('+') {
        let t = token.trim().to_ascii_uppercase();
        match t.as_str() {
            "CTRL" => mods |= MOD_CONTROL,
            "ALT" => mods |= MOD_ALT,
            "SHIFT" => mods |= MOD_SHIFT,
            "WIN" => mods |= MOD_WIN,
            _ => {
                if key.is_some() {
                    return Err("В сочетании должна быть одна основная клавиша".into());
                }
                let vk = match t.as_str() {
                    "LEFT" => VK_LEFT as u32,
                    "RIGHT" => VK_RIGHT as u32,
                    "UP" => VK_UP as u32,
                    "DOWN" => VK_DOWN as u32,
                    "SPACE" => VK_SPACE as u32,
                    "INSERT" => VK_INSERT as u32,
                    "HOME" => VK_HOME as u32,
                    "END" => VK_END as u32,
                    "PAGEUP" => VK_PRIOR as u32,
                    "PAGEDOWN" => VK_NEXT as u32,
                    _ if t.len() == 1 && t.as_bytes()[0].is_ascii_alphanumeric() => {
                        t.as_bytes()[0] as u32
                    }
                    _ if t.starts_with('F') => {
                        let n = t[1..].parse::<u32>().map_err(|_| "Неизвестная клавиша")?;
                        if !(1..=24).contains(&n) {
                            return Err("Допустимы F1–F24".into());
                        }
                        VK_F1 as u32 + n - 1
                    }
                    _ => return Err(format!("Неизвестная клавиша: {token}")),
                };
                key = Some(vk);
            }
        }
    }
    if mods == 0 {
        return Err("Добавьте Ctrl, Alt, Shift или Win".into());
    }
    Ok((mods, key.ok_or("Укажите основную клавишу")?))
}
pub fn autostart_enabled() -> bool {
    unsafe {
        let mut key = std::ptr::null_mut();
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            wide("Software\\Microsoft\\Windows\\CurrentVersion\\Run").as_ptr(),
            0,
            KEY_QUERY_VALUE,
            &mut key,
        ) != 0
        {
            return false;
        }
        let ok = RegQueryValueExW(
            key,
            wide("SwiftCrosshair").as_ptr(),
            std::ptr::null(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        ) == 0;
        RegCloseKey(key);
        ok
    }
}
pub fn set_autostart(enabled: bool) -> Result<(), String> {
    unsafe {
        let mut key = std::ptr::null_mut();
        let status = RegCreateKeyExW(
            HKEY_CURRENT_USER,
            wide("Software\\Microsoft\\Windows\\CurrentVersion\\Run").as_ptr(),
            0,
            std::ptr::null(),
            0,
            KEY_SET_VALUE,
            std::ptr::null(),
            &mut key,
            std::ptr::null_mut(),
        );
        if status != 0 {
            return Err(format!("Ошибка реестра: {status}"));
        }
        let result = if enabled {
            let exe = std::env::current_exe().map_err(|e| e.to_string())?;
            let value = wide(&format!("\"{}\"", exe.display()));
            RegSetValueExW(
                key,
                wide("SwiftCrosshair").as_ptr(),
                0,
                REG_SZ,
                value.as_ptr() as *const u8,
                (value.len() * 2) as u32,
            )
        } else {
            RegDeleteValueW(key, wide("SwiftCrosshair").as_ptr())
        };
        RegCloseKey(key);
        if result == 0 || (!enabled && result == ERROR_FILE_NOT_FOUND) {
            Ok(())
        } else {
            Err(format!("Ошибка автозапуска: {result}"))
        }
    }
}
pub fn notify_ready(exe: &Path) {
    unsafe {
        let title = wide("SwiftCrosshair готов");
        let text = wide(&format!(
            "Сборка и проверки завершены.\n\nEXE: {}\n\nПодробный отчёт — в чате Codex.",
            exe.display()
        ));
        MessageBoxW(
            std::ptr::null_mut(),
            text.as_ptr(),
            title.as_ptr(),
            MB_OK | MB_ICONINFORMATION | MB_TOPMOST | MB_SETFOREGROUND,
        );
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "Creates a short-lived real Win32 overlay on an interactive desktop"]
    fn windows_overlay_contract() {
        let mut c = Config {
            enabled: true,
            ..Config::default()
        };
        // Simulate a conflict in a new v2 shortcut before registering the old
        // four shortcuts. Their registration must survive that conflict.
        unsafe {
            assert_ne!(
                RegisterHotKey(
                    std::ptr::null_mut(),
                    31415,
                    MOD_CONTROL | MOD_ALT,
                    VK_NEXT as u32
                ),
                0
            );
        }
        let n = Native::start(egui::Context::default(), c.clone()).unwrap();
        unsafe {
            assert!(!n.snapshot().hotkeys_ok);
            assert_eq!(
                RegisterHotKey(
                    std::ptr::null_mut(),
                    31416,
                    MOD_CONTROL | MOD_ALT,
                    b'X' as u32
                ),
                0
            );
            UnregisterHotKey(std::ptr::null_mut(), 31415);
            SendMessageW(n.hwnd as HWND, UPDATE, 1, 0);
            assert!(
                n.snapshot().hotkeys_ok,
                "registration must recover after the conflict is released"
            );
            let w = FindWindowW(wide("SwiftCrosshairOverlay").as_ptr(), std::ptr::null());
            assert!(!w.is_null());
            let style = GetWindowLongW(w, GWL_EXSTYLE) as u32;
            for flag in [
                WS_EX_LAYERED,
                WS_EX_TRANSPARENT,
                WS_EX_NOACTIVATE,
                WS_EX_TOOLWINDOW,
                WS_EX_TOPMOST,
            ] {
                assert_ne!(style & flag, 0);
            }
            assert_ne!(IsWindowVisible(w), 0);
            let mut r: RECT = std::mem::zeroed();
            GetWindowRect(w, &mut r);
            let monitors = n.monitors();
            let m = select_monitors(&monitors, &MonitorMode::Primary, None)[0];
            let (cx, cy) = m.center();
            let f = render::render(c.active());
            assert_eq!(
                (r.left, r.top, r.right - r.left, r.bottom - r.top),
                (cx + f.dx, cy + f.dy, f.width, f.height)
            );
            c.active_mut().offset = [-21, 13];
            n.update(&c);
            SendMessageW(n.hwnd as HWND, UPDATE, 0, 0);
            assert_eq!(
                FindWindowW(wide("SwiftCrosshairOverlay").as_ptr(), std::ptr::null()),
                w
            );
            GetWindowRect(w, &mut r);
            assert_eq!((r.left, r.top), (cx + f.dx - 21, cy + f.dy + 13));
            assert_eq!(SendMessageW(w, WM_NCHITTEST, 0, 0), HTTRANSPARENT as isize);
            let exe = std::env::current_exe().unwrap();
            let _ = application_icon(&exe.to_string_lossy());
            let before = crate::diagnostics::sample(None);
            let uploads = n.uploads();
            for i in 0..64 {
                c.active_mut().name = format!("Metadata {i}");
                c.active_mut().favorite = i % 2 == 0;
                n.update(&c);
                SendMessageW(n.hwnd as HWND, UPDATE, 0, 0);
            }
            assert_eq!(
                n.uploads(),
                uploads,
                "metadata must not repaint the overlay"
            );
            for i in 0..128 {
                c.active_mut().offset = [i - 64, 13];
                n.update(&c);
                SendMessageW(n.hwnd as HWND, UPDATE, 0, 0);
                let _ = application_icon(&exe.to_string_lossy());
            }
            let after = crate::diagnostics::sample(Some(&before));
            assert!(
                after.gdi <= before.gdi + 2,
                "GDI leak: {} -> {}",
                before.gdi,
                after.gdi
            );
            assert!(
                after.handles <= before.handles + 8,
                "handle leak: {} -> {}",
                before.handles,
                after.handles
            );
            println!(
                "Resource stress: GDI {} -> {}, handles {} -> {}, bitmap uploads {}",
                before.gdi,
                after.gdi,
                before.handles,
                after.handles,
                n.uploads() - uploads
            );
            c.enabled = false;
            n.update(&c);
            SendMessageW(n.hwnd as HWND, UPDATE, 0, 0);
            assert_eq!(IsWindowVisible(w), 0);
            SendMessageW(n.hwnd as HWND, WM_HOTKEY, 0, 0);
            assert!(n.events().iter().any(|e| matches!(e, Event::Toggle)));
        }
    }
    #[test]
    fn hotkey_parser() {
        assert_eq!(
            parse_hotkey("Ctrl+Alt+X").unwrap(),
            (MOD_CONTROL | MOD_ALT, 88)
        );
        assert!(parse_hotkey("Ctrl+F25").is_err());
        assert!(parse_hotkey("X").is_err());
        assert!(parse_hotkey("Ctrl+X+Y").is_err());
    }
    #[test]
    fn negative_coordinates_and_fallback() {
        assert_eq!(
            center_for(CenterMode::Client, (-960, 540), Some((-340, 170)), [1, 2]),
            (-340, 170)
        );
        assert_eq!(
            center_for(CenterMode::Client, (-960, 540), None, [1, 2]),
            (-960, 540)
        );
        assert_eq!(
            center_for(CenterMode::Manual, (960, 540), None, [-800, 77]),
            (-800, 77)
        );
        let all = vec![Monitor {
            device: "left".into(),
            name: "".into(),
            x: -1920,
            y: 0,
            width: 1920,
            height: 1080,
            hz: 60,
            dpi: 144,
            primary: true,
        }];
        assert_eq!(all[0].center(), (-960, 540));
        assert_eq!(
            select_monitors(&all, &MonitorMode::Device("gone".into()), None)[0].device,
            "left"
        );
    }
}
