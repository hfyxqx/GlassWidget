#![allow(non_snake_case)]

use crate::win32::*;
use std::ffi::c_void;
use std::mem::{size_of, zeroed};
use std::path::PathBuf;
use std::ptr::null_mut;
use std::sync::atomic::{AtomicU32, Ordering};

const WCA_ACCENT_POLICY: i32 = 19;
const ACCENT_DISABLED: i32 = 0;
const ACCENT_ENABLE_GRADIENT: i32 = 1;
const ACCENT_ENABLE_TRANSPARENTGRADIENT: i32 = 2;
const ACCENT_ENABLE_BLURBEHIND: i32 = 3;
const ACCENT_ENABLE_ACRYLICBLURBEHIND: i32 = 4;

const STATE_COUNT: usize = 7;
pub const DESKTOP: usize = 0;
pub const VISIBLE: usize = 1;
pub const MAXIMIZED: usize = 2;
pub const START: usize = 3;
pub const SEARCH: usize = 4;
pub const TASK_VIEW: usize = 5;
pub const BATTERY: usize = 6;

const STATE_KEYS: [&str; STATE_COUNT] = [
    "TB_DESKTOP",
    "TB_VISIBLE",
    "TB_MAXIMIZED",
    "TB_START",
    "TB_SEARCH",
    "TB_TASKVIEW",
    "TB_BATTERY",
];

const STATE_LABELS: [&str; STATE_COUNT] = [
    "桌面",
    "普通窗口",
    "最大化窗口",
    "开始菜单打开",
    "搜索打开",
    "任务视图打开",
    "省电模式",
];

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Accent {
    Normal,
    Opaque,
    Clear,
    Blur,
    Acrylic,
}

const ACCENTS: [Accent; 5] = [
    Accent::Normal,
    Accent::Opaque,
    Accent::Clear,
    Accent::Blur,
    Accent::Acrylic,
];

impl Accent {
    fn key(self) -> &'static str {
        match self {
            Accent::Normal => "normal",
            Accent::Opaque => "opaque",
            Accent::Clear => "clear",
            Accent::Blur => "blur",
            Accent::Acrylic => "acrylic",
        }
    }
    fn label(self) -> &'static str {
        match self {
            Accent::Normal => "默认",
            Accent::Opaque => "不透明",
            Accent::Clear => "透明",
            Accent::Blur => "模糊",
            Accent::Acrylic => "亚克力",
        }
    }
    fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "normal" => Some(Accent::Normal),
            "opaque" => Some(Accent::Opaque),
            "clear" => Some(Accent::Clear),
            "blur" => Some(Accent::Blur),
            "acrylic" => Some(Accent::Acrylic),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Appearance {
    pub enabled: bool,
    pub accent: Accent,
    pub color: u32, // 0xAARRGGBB
}

impl Appearance {
    fn new(enabled: bool, accent: Accent, color: u32) -> Self {
        Self { enabled, accent, color }
    }
    fn parse(s: &str) -> Option<Self> {
        let mut parts = s.split(',');
        let enabled = match parts.next()?.trim() {
            "1" | "true" | "True" => true,
            "0" | "false" | "False" => false,
            _ => return None,
        };
        let accent = Accent::parse(parts.next()?)?;
        let color = u32::from_str_radix(parts.next()?.trim().trim_start_matches('#'), 16).ok()?;
        Some(Self { enabled, accent, color })
    }
    fn serialize(&self) -> String {
        format!(
            "{},{},{:08X}",
            if self.enabled { 1 } else { 0 },
            self.accent.key(),
            self.color
        )
    }
    fn alpha(&self) -> u8 {
        ((self.color >> 24) & 0xFF) as u8
    }
    fn rgb(&self) -> u32 {
        self.color & 0x00FF_FFFF
    }
}

#[derive(Clone, Copy)]
pub struct Config {
    pub enabled: bool,
    pub states: [Appearance; STATE_COUNT],
}

impl Config {
    fn defaults() -> Self {
        Self {
            enabled: true,
            states: [
                Appearance::new(true, Accent::Clear, 0x0000_0000),  // 桌面：透明
                Appearance::new(false, Accent::Normal, 0x0000_0000), // 普通窗口：默认任务栏
                Appearance::new(true, Accent::Blur, 0x0000_0000),   // 最大化：模糊
                Appearance::new(false, Accent::Normal, 0x0000_0000),
                Appearance::new(false, Accent::Normal, 0x0000_0000),
                Appearance::new(true, Accent::Normal, 0x0000_0000), // 任务视图：默认
                Appearance::new(false, Accent::Opaque, 0x0000_0000),
            ],
        }
    }
}

pub fn load_config() -> Config {
    let mut cfg = Config::defaults();
    if let Some(v) = crate::read_cfg_value("TASKBAR") {
        cfg.enabled = v.trim() == "1";
    }
    for i in 0..STATE_COUNT {
        if let Some(v) = crate::read_cfg_value(STATE_KEYS[i]) {
            if let Some(a) = Appearance::parse(&v) {
                cfg.states[i] = a;
            }
        }
    }
    // 桌面外观是基础外观（其它状态未启用时的兜底），不可关闭
    cfg.states[DESKTOP].enabled = true;
    cfg
}

pub fn save_config(cfg: &Config) {
    let mut keys: Vec<&str> = Vec::with_capacity(STATE_COUNT + 1);
    let mut vals: Vec<String> = Vec::with_capacity(STATE_COUNT + 1);
    keys.push("TASKBAR");
    vals.push(if cfg.enabled { "1".into() } else { "0".into() });
    for i in 0..STATE_COUNT {
        keys.push(STATE_KEYS[i]);
        vals.push(cfg.states[i].serialize());
    }
    let pairs: Vec<(&str, &str)> = keys
        .iter()
        .zip(vals.iter())
        .map(|(k, v)| (*k, v.as_str()))
        .collect();
    crate::write_cfg_values(&pairs);
}

pub fn summary(cfg: &Config) -> String {
    let mut parts = vec![format!(
        "启用={}",
        if cfg.enabled { "是" } else { "否" }
    )];
    for i in 0..STATE_COUNT {
        let a = &cfg.states[i];
        if a.enabled {
            parts.push(format!(
                "{}={}:#{:08X}",
                STATE_LABELS[i],
                a.accent.label(),
                a.color
            ));
        }
    }
    parts.join(" ")
}

// ---------- 动态状态判定 ----------
fn basename_lower(path: &str) -> String {
    path.rsplit(['\\', '/'])
        .next()
        .unwrap_or("")
        .to_ascii_lowercase()
}

unsafe fn process_name_of(hwnd: HWND) -> String {
    let mut pid: DWORD = 0;
    GetWindowThreadProcessId(hwnd, &mut pid);
    if pid == 0 {
        return String::new();
    }
    let h = OpenProcess(0x1000, 0, pid);
    if h.is_null() {
        return String::new();
    }
    let mut buf = [0u16; 512];
    let mut len = buf.len() as DWORD;
    let ok = QueryFullProcessImageNameW(h, 0, buf.as_mut_ptr(), &mut len);
    CloseHandle(h);
    if ok == 0 {
        return String::new();
    }
    basename_lower(&String::from_utf16_lossy(&buf[..len as usize]))
}

unsafe fn window_title(hwnd: HWND) -> String {
    let n = GetWindowTextLengthW(hwnd);
    if n <= 0 {
        return String::new();
    }
    let mut buf = vec![0u16; n as usize + 1];
    let m = GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
    if m <= 0 {
        return String::new();
    }
    String::from_utf16_lossy(&buf[..m as usize])
}

fn is_own_class(c: &str) -> bool {
    matches!(
        c,
        "SleepGlassMain"
            | "SleepGlassDialog"
            | "FloatingToolsGuide"
            | "FloatingToolsMonitor"
            | "FloatingToolsDeskBox"
            | "#32768"
    )
}

fn is_desktop_window_class(c: &str) -> bool {
    matches!(c, "Progman" | "WorkerW")
}

unsafe fn battery_saver_active() -> bool {
    let mut st: SYSTEM_POWER_STATUS = zeroed();
    if GetSystemPowerStatus(&mut st) == 0 {
        return false;
    }
    st.SystemStatusFlag == 1
}

unsafe fn is_maximized_or_fullscreen(root: HWND) -> bool {
    if root.is_null() || IsWindowVisible(root) == 0 || IsIconic(root) != 0 {
        return false;
    }
    if IsZoomed(root) != 0 {
        return true;
    }
    let mut r: RECT = zeroed();
    if GetWindowRect(root, &mut r) == 0 {
        return false;
    }
    let mon = MonitorFromWindow(root, MONITOR_DEFAULTTONEAREST);
    let mut mi: MONITORINFO = zeroed();
    mi.cbSize = size_of::<MONITORINFO>() as DWORD;
    if GetMonitorInfoW(mon, &mut mi) == 0 {
        return false;
    }
    let m = mi.rcMonitor;
    r.left <= m.left && r.top <= m.top && r.right >= m.right && r.bottom >= m.bottom
}

struct Detector {
    last_root: HWND,
}

impl Detector {
    fn new() -> Self {
        Self { last_root: null_mut() }
    }

    unsafe fn detect(&mut self) -> usize {
        let fg = GetForegroundWindow();
        let mut root = if fg.is_null() {
            null_mut()
        } else {
            let r = GetAncestor(fg, GA_ROOT);
            if r.is_null() { fg } else { r }
        };
        let mut cls = crate::class_name_of(root);
        if root.is_null() || is_own_class(&cls) {
            root = self.last_root;
            cls = crate::class_name_of(root);
        } else {
            self.last_root = root;
        }

        if root.is_null() {
            return VISIBLE;
        }
        if is_desktop_window_class(&cls) {
            return DESKTOP;
        }
        if matches!(cls.as_str(), "Shell_TrayWnd" | "Shell_SecondaryTrayWnd") {
            return VISIBLE;
        }

        if cls == "XamlExplorerHostIslandWindow" {
            let title = window_title(root).to_lowercase();
            if title == "任务视图" || title == "task view" {
                return TASK_VIEW;
            }
            if title == "开始" || title == "start" {
                return START;
            }
            if title == "搜索" || title == "search" {
                return SEARCH;
            }
            return VISIBLE;
        }
        let proc_name = process_name_of(root);
        if proc_name == "startmenuexperiencehost.exe" {
            return START;
        }
        if matches!(proc_name.as_str(), "searchhost.exe" | "searchapp.exe" | "searchui.exe") {
            return SEARCH;
        }
        if matches!(
            cls.as_str(),
            "TaskSwitcherWnd" | "MultitaskingViewFrame" | "TaskViewHost"
        ) {
            return TASK_VIEW;
        }
        if proc_name == "explorer.exe" && cls == "Windows.UI.Core.CoreWindow" {
            let title = window_title(root).to_lowercase();
            if title == "task view" || title == "任务视图" {
                return TASK_VIEW;
            }
            if title == "start" || title == "开始" {
                return START;
            }
            if title == "search" || title == "搜索" {
                return SEARCH;
            }
        }
        if cls == "Windows.UI.Core.CoreWindow" {
            let title = window_title(root).to_lowercase();
            if title == "start" || title == "开始" {
                return START;
            }
            if title == "search" || title == "搜索" {
                return SEARCH;
            }
        }
        if battery_saver_active() {
            return BATTERY;
        }
        if is_maximized_or_fullscreen(root) {
            return MAXIMIZED;
        }
        VISIBLE
    }
}

fn resolve(cfg: &Config, state: usize) -> Option<Appearance> {
    if !cfg.enabled {
        return None;
    }
    if state == DESKTOP {
        return Some(cfg.states[DESKTOP]);
    }
    if cfg.states[state].enabled {
        return Some(cfg.states[state]);
    }
    if state != VISIBLE && cfg.states[VISIBLE].enabled {
        return Some(cfg.states[VISIBLE]);
    }
    Some(cfg.states[DESKTOP])
}

// ---------- 应用到任务栏窗口 ----------
unsafe extern "system" fn enum_taskbar_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let cls = crate::class_name_of(hwnd);
    if cls == "Shell_TrayWnd" || cls == "Shell_SecondaryTrayWnd" {
        let v = &mut *(lparam as *mut Vec<HWND>);
        v.push(hwnd);
    }
    1
}

unsafe fn enum_taskbars() -> Vec<HWND> {
    let mut v: Vec<HWND> = Vec::new();
    EnumWindows(Some(enum_taskbar_proc), &mut v as *mut _ as LPARAM);
    if v.is_empty() {
        let h = FindWindowW(wide("Shell_TrayWnd").as_ptr(), null_mut());
        if !h.is_null() {
            v.push(h);
        }
    }
    v.sort_by_key(|h| *h as isize);
    v
}

fn argb_to_gradient(color: u32) -> u32 {
    let a = (color >> 24) & 0xFF;
    let r = (color >> 16) & 0xFF;
    let g = (color >> 8) & 0xFF;
    let b = color & 0xFF;
    (a << 24) | (b << 16) | (g << 8) | r
}

fn is_windows_11() -> bool {
    static V: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *V.get_or_init(|| unsafe {
        let ntdll = GetModuleHandleW(wide("ntdll.dll").as_ptr());
        if ntdll.is_null() {
            return false;
        }
        let p = GetProcAddress(ntdll, b"RtlGetNtVersionNumbers\0".as_ptr());
        if p.is_null() {
            return false;
        }
        type Fn = unsafe extern "system" fn(*mut u32, *mut u32, *mut u32);
        let f: Fn = std::mem::transmute(p);
        let (mut maj, mut min, mut build) = (0u32, 0u32, 0u32);
        f(&mut maj, &mut min, &mut build);
        let build = build & 0xFFFF;
        maj > 10 || (maj == 10 && build >= 22000)
    })
}

type SetWcaFn = unsafe extern "system" fn(HWND, *mut WINDOWCOMPOSITIONATTRIBDATA) -> BOOL;

fn set_wca() -> Option<SetWcaFn> {
    static PTR: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    let v = *PTR.get_or_init(|| unsafe {
        let user32 = GetModuleHandleW(wide("user32.dll").as_ptr());
        if user32.is_null() {
            return 0usize;
        }
        GetProcAddress(user32, b"SetWindowCompositionAttribute\0".as_ptr()) as usize
    });
    if v == 0 {
        None
    } else {
        Some(unsafe { std::mem::transmute::<usize, SetWcaFn>(v) })
    }
}

unsafe fn apply_window(hwnd: HWND, appearance: Option<Appearance>) {
    if hwnd.is_null() || IsWindow(hwnd) == 0 {
        return;
    }
    let func = match set_wca() {
        Some(f) => f,
        None => return,
    };
    let (state, flags, color) = match appearance {
        None => (ACCENT_DISABLED, 0, 0),
        Some(a) => match a.accent {
            Accent::Normal => (ACCENT_DISABLED, 0, 0),
            Accent::Opaque => (ACCENT_ENABLE_GRADIENT, 2, argb_to_gradient(a.color) | 0xFF00_0000),
            Accent::Clear => (ACCENT_ENABLE_TRANSPARENTGRADIENT, 2, argb_to_gradient(a.color)),
            Accent::Blur => {
                let mut c = argb_to_gradient(a.color);
                if (c >> 24) == 0 {
                    c |= 0x0100_0000;
                }
                // Win11 上 BLURBEHIND 需要 AccentFlags=0，否则退回不透明默认色
                (ACCENT_ENABLE_BLURBEHIND, if is_windows_11() { 0 } else { 2 }, c)
            }
            Accent::Acrylic => {
                let mut c = argb_to_gradient(a.color);
                if (c >> 24) == 0 {
                    c |= 0x0100_0000;
                }
                (ACCENT_ENABLE_ACRYLICBLURBEHIND, 0, c)
            }
        },
    };
    let mut policy = ACCENT_POLICY {
        AccentState: state,
        AccentFlags: flags,
        GradientColor: color,
        AnimationId: 0,
    };
    let mut data = WINDOWCOMPOSITIONATTRIBDATA {
        Attrib: WCA_ACCENT_POLICY,
        pvData: &mut policy as *mut ACCENT_POLICY as *mut c_void,
        cbData: size_of::<ACCENT_POLICY>(),
    };
    func(hwnd, &mut data);
}

pub struct Runtime {
    hwnds: Vec<HWND>,
    last_sig: Option<u64>,
    last_apply: u64,
    force: bool,
    detector: Detector,
    tap: Option<TapBridge>,
}

impl Runtime {
    pub fn new() -> Self {
        Self {
            hwnds: Vec::new(),
            last_sig: None,
            last_apply: 0,
            force: false,
            detector: Detector::new(),
            tap: None,
        }
    }

    fn signature(a: Option<Appearance>) -> u64 {
        match a {
            None => 0xFFFF_FFFF_FFFF_FFFF,
            Some(x) => {
                ((if x.enabled { 1u64 } else { 0 }) << 40)
                    | ((x.accent as u64) << 32)
                    | x.color as u64
            }
        }
    }

    pub unsafe fn invalidate(&mut self) {
        self.force = true;
    }

    pub unsafe fn tick(&mut self, cfg: &Config) {
        let state = self.detector.detect();
        let desired = resolve(cfg, state);
        if is_windows_11() {
            self.tick_tap(desired);
            return;
        }
        let sig = Self::signature(desired);
        let hwnds = enum_taskbars();
        let now = GetTickCount64();
        let changed = hwnds != self.hwnds || self.last_sig != Some(sig);
        let periodic = cfg.enabled && now.saturating_sub(self.last_apply) >= 4000;
        if changed || self.force || periodic {
            for &h in &hwnds {
                apply_window(h, desired);
            }
            self.hwnds = hwnds;
            self.last_sig = Some(sig);
            self.last_apply = now;
            self.force = false;
        }
    }

    unsafe fn tick_tap(&mut self, desired: Option<Appearance>) {
        if self.tap.is_none() {
            self.tap = TapBridge::new();
        }
        let tap = match self.tap.as_mut() {
            Some(t) => t,
            None => return,
        };
        tap.publish(desired);
        let pid = taskbar_owner_pid();
        if pid == 0 {
            self.force = false;
            return;
        }
        let now = GetTickCount64();
        if tap.seen_pid != pid {
            // explorer 重启后等 XAML 任务栏初始化完成再注入，首次启动立即注入
            if tap.seen_pid != 0 {
                tap.ready_at = now.saturating_add(3500);
            }
            tap.seen_pid = pid;
            tap.injected_pid = 0;
            tap.last_attempt_pid = 0;
            tap.last_attempt = 0;
        }
        if now < tap.ready_at {
            self.force = false;
            return;
        }
        let failed = INJECT_FAIL_PID.swap(0, Ordering::Relaxed);
        if failed == pid && tap.injected_pid == pid {
            tap.injected_pid = 0;
        }
        let inflight = INJECT_INFLIGHT_PID.load(Ordering::Relaxed);
        let retry_ok = tap.last_attempt_pid != pid || now.saturating_sub(tap.last_attempt) >= 2000;
        let need = pid != tap.injected_pid && retry_ok && inflight != pid;
        if need {
            tap.last_attempt = now;
            tap.last_attempt_pid = pid;
            if let Some(path) = tap_dll_path() {
                // 注入要跨进程 LoadLibrary，开机时 explorer 忙可能阻塞数百毫秒~数秒，改由后台线程执行
                INJECT_INFLIGHT_PID.store(pid, Ordering::Relaxed);
                tap.injected_pid = pid;
                std::thread::spawn(move || {
                    let ok = inject_tap_dll(pid, &path);
                    if !ok {
                        INJECT_FAIL_PID.store(pid, Ordering::Relaxed);
                    }
                    INJECT_INFLIGHT_PID.store(0, Ordering::Relaxed);
                });
            }
        }
        self.force = false;
    }

    pub unsafe fn shutdown(&mut self) {
        if let Some(tap) = self.tap.as_mut() {
            tap.publish(None);
        }
        for &h in &self.hwnds {
            apply_window(h, None);
        }
    }
}

// ---------- Windows 11 XAML 任务栏钩子 ----------
const TAP_SHARED_NAME: &str = "Local\\FloatingToolsTaskbarState";
const TAP_EVENT_NAME: &str = "Local\\FloatingToolsTaskbarEvent";
const TAP_SHARED_VERSION: u32 = 3;
const TAP_SHARED_SIZE: usize = 64;
const TAP_DLL: &[u8] = include_bytes!("../../ft_taskbar.dll");

#[repr(C)]
#[derive(Clone, Copy)]
struct SharedState {
    version: u32,
    accent: u32, // 0 默认 1 不透明 2 透明 3 模糊 4 亚克力
    color: u32,  // 0xAARRGGBB
    seq: u32,
    pid: u32,
}

fn encode_desired(app: Option<Appearance>) -> (u32, u32) {
    match app {
        None => (0, 0),
        Some(a) => match a.accent {
            Accent::Normal => (0, 0),
            Accent::Opaque => (1, a.color | 0xFF00_0000),
            Accent::Clear => (2, a.color),
            Accent::Blur => (3, a.color),
            Accent::Acrylic => (4, a.color),
        },
    }
}

fn fnv1a64(data: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for &b in data {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

fn tap_dll_path() -> Option<PathBuf> {
    static PATH_CELL: std::sync::OnceLock<Option<PathBuf>> = std::sync::OnceLock::new();
    PATH_CELL
        .get_or_init(|| {
            let base = std::env::var_os("LOCALAPPDATA")
                .map(PathBuf::from)
                .unwrap_or_else(std::env::temp_dir);
            let dir = base.join("FloatingTools");
            if std::fs::create_dir_all(&dir).is_err() {
                return None;
            }
            let path = dir.join(format!("ft_taskbar_{:016x}.dll", fnv1a64(TAP_DLL)));
            let need = match std::fs::metadata(&path) {
                Ok(m) => m.len() != TAP_DLL.len() as u64,
                Err(_) => true,
            };
            if need && std::fs::write(&path, TAP_DLL).is_err() {
                return None;
            }
            Some(path)
        })
        .clone()
}

unsafe fn taskbar_owner_pid() -> u32 {
    let h = FindWindowW(wide("Shell_TrayWnd").as_ptr(), null_mut());
    if h.is_null() {
        return 0;
    }
    let mut pid: DWORD = 0;
    GetWindowThreadProcessId(h, &mut pid);
    pid
}

unsafe fn inject_tap_dll(pid: u32, path: &std::path::Path) -> bool {
    let hp = OpenProcess(0x001F_0FFF, 0, pid);
    if hp.is_null() {
        crate::log("任务栏钩子注入失败: OpenProcess");
        return false;
    }
    let wpath = wide(&path.to_string_lossy());
    let bytes = wpath.len() * size_of::<u16>();
    let remote = VirtualAllocEx(hp, null_mut(), bytes, MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE);
    if remote.is_null() {
        CloseHandle(hp);
        crate::log("任务栏钩子注入失败: VirtualAllocEx");
        return false;
    }
    let mut written: usize = 0;
    let ok = WriteProcessMemory(hp, remote, wpath.as_ptr() as *const c_void, bytes, &mut written);
    let mut code: DWORD = 0;
    let mut started = false;
    if ok != 0 {
        let k32 = GetModuleHandleW(wide("kernel32.dll").as_ptr());
        let load = GetProcAddress(k32, b"LoadLibraryW\0".as_ptr());
        if !load.is_null() {
            let mut tid: DWORD = 0;
            let th = CreateRemoteThread(hp, null_mut(), 0, load as *mut c_void, remote, 0, &mut tid);
            if !th.is_null() {
                WaitForSingleObject(th, 5000);
                GetExitCodeThread(th, &mut code);
                CloseHandle(th);
                started = code != 0;
            }
        }
    }
    VirtualFreeEx(hp, remote, 0, MEM_RELEASE);
    CloseHandle(hp);
    if started {
        crate::log(&format!("任务栏钩子已注入 explorer (pid={})", pid));
    } else {
        crate::log("任务栏钩子注入失败");
    }
    started
}

static INJECT_INFLIGHT_PID: AtomicU32 = AtomicU32::new(0);
static INJECT_FAIL_PID: AtomicU32 = AtomicU32::new(0);

struct TapBridge {
    _map: HANDLE,
    view: *mut SharedState,
    event: HANDLE,
    seq: u32,
    last: Option<(u32, u32)>,
    last_pid: u32,
    injected_pid: u32,
    last_attempt: u64,
    last_attempt_pid: u32,
    seen_pid: u32,
    ready_at: u64,
}

impl TapBridge {
    unsafe fn new() -> Option<Self> {
        let name = wide(TAP_SHARED_NAME);
        let map = CreateFileMappingW(
            INVALID_HANDLE_VALUE,
            null_mut(),
            PAGE_READWRITE,
            0,
            TAP_SHARED_SIZE as DWORD,
            name.as_ptr(),
        );
        if map.is_null() {
            crate::log("创建任务栏共享内存失败");
            return None;
        }
        let view = MapViewOfFile(map, FILE_MAP_ALL_ACCESS, 0, 0, TAP_SHARED_SIZE) as *mut SharedState;
        if view.is_null() {
            CloseHandle(map);
            crate::log("映射任务栏共享内存失败");
            return None;
        }
        let ev_name = wide(TAP_EVENT_NAME);
        let event = CreateEventW(null_mut(), 0, 0, ev_name.as_ptr());
        let seq = (*view).seq;
        Some(Self {
            _map: map,
            view,
            event,
            seq,
            last: None,
            last_pid: 0,
            injected_pid: 0,
            last_attempt: 0,
            last_attempt_pid: 0,
            seen_pid: 0,
            ready_at: 0,
        })
    }

    unsafe fn publish(&mut self, app: Option<Appearance>) {
        let (accent, color) = encode_desired(app);
        let pid = GetCurrentProcessId();
        if self.last == Some((accent, color))
            && self.last_pid == pid
            && (*self.view).version == TAP_SHARED_VERSION
        {
            return;
        }
        self.seq = self.seq.wrapping_add(1);
        let p = self.view;
        (*p).accent = accent;
        (*p).color = color;
        (*p).pid = pid;
        (*p).seq = self.seq;
        std::sync::atomic::fence(Ordering::SeqCst);
        (*p).version = TAP_SHARED_VERSION;
        self.last = Some((accent, color));
        self.last_pid = pid;
        // 立即唤醒 explorer 内的钩子线程，不等它的 100ms 轮询
        if !self.event.is_null() {
            SetEvent(self.event);
        }
    }
}

// ---------- 右键菜单 ----------
const MENU_ENABLE: usize = 900;
const MENU_BASE: usize = 1000;
const STATE_STRIDE: usize = 26;

const ALPHAS: [u8; 11] = [0, 26, 51, 77, 102, 128, 153, 179, 204, 230, 255];
const ALPHA_LABELS: [&str; 11] = [
    "0%", "10%", "20%", "30%", "40%", "50%", "60%", "70%", "80%", "90%", "100%",
];
const COLOR_PRESETS: [(&str, u32); 4] = [
    ("黑色", 0x000000),
    ("深灰", 0x202020),
    ("蓝黑", 0x1F2937),
    ("白色", 0xFFFFFF),
];

unsafe fn add_item(menu: HMENU, flags: UINT, id: usize, text: &str) {
    if menu.is_null() {
        return;
    }
    let w = wide(text);
    AppendMenuW(menu, flags, id, w.as_ptr());
}

unsafe fn add_submenu(parent: HMENU, sub: HMENU, text: &str) {
    if parent.is_null() || sub.is_null() {
        return;
    }
    let w = wide(text);
    AppendMenuW(parent, MF_POPUP, sub as usize, w.as_ptr());
}

pub unsafe fn append_settings_menu(menu: HMENU, cfg: &Config) {
    if menu.is_null() {
        return;
    }
    let flags = MF_STRING | if cfg.enabled { MF_CHECKED } else { 0 };
    add_item(menu, flags, MENU_ENABLE, "启用任务栏透明");
    add_item(menu, MF_SEPARATOR, 0, "");
    for i in 0..STATE_COUNT {
        let a = &cfg.states[i];
        let sub = CreatePopupMenu();
        if sub.is_null() {
            continue;
        }
        let enable_flags = MF_STRING | if a.enabled { MF_CHECKED } else { 0 };
        if i != DESKTOP {
            add_item(sub, enable_flags, MENU_BASE + i * STATE_STRIDE + 1, "启用");
        }

        let accents = CreatePopupMenu();
        for (idx, acc) in ACCENTS.iter().enumerate() {
            let f = MF_STRING | if *acc == a.accent { MF_CHECKED } else { 0 };
            add_item(accents, f, MENU_BASE + i * STATE_STRIDE + 2 + idx, acc.label());
        }
        add_submenu(sub, accents, "外观");

        let alphas = CreatePopupMenu();
        let cur_alpha = a.alpha();
        for (idx, val) in ALPHAS.iter().enumerate() {
            let f = MF_STRING | if cur_alpha == *val { MF_CHECKED } else { 0 };
            add_item(alphas, f, MENU_BASE + i * STATE_STRIDE + 7 + idx, ALPHA_LABELS[idx]);
        }
        add_submenu(sub, alphas, "色调不透明度");

        let colors = CreatePopupMenu();
        let cur_rgb = a.rgb();
        for (idx, (name, rgb)) in COLOR_PRESETS.iter().enumerate() {
            let f = MF_STRING | if cur_rgb == *rgb { MF_CHECKED } else { 0 };
            add_item(colors, f, MENU_BASE + i * STATE_STRIDE + 18 + idx, name);
        }
        add_submenu(sub, colors, "色调");

        add_submenu(menu, sub, STATE_LABELS[i]);
    }
}

pub fn handle_menu_command(cmd: usize, cfg: &mut Config) -> bool {
    if cmd == MENU_ENABLE {
        cfg.enabled = !cfg.enabled;
        return true;
    }
    if cmd < MENU_BASE {
        return false;
    }
    let rel = cmd - MENU_BASE;
    let state = rel / STATE_STRIDE;
    let sub = rel % STATE_STRIDE;
    if state >= STATE_COUNT {
        return false;
    }
    let a = &mut cfg.states[state];
    match sub {
        1 if state != DESKTOP => {
            a.enabled = !a.enabled;
            true
        }
        2..=6 => {
            let accent = ACCENTS[sub - 2];
            if accent == Accent::Opaque && a.alpha() == 0 {
                a.color |= 0xFF00_0000;
            }
            a.accent = accent;
            true
        }
        7..=17 => {
            let alpha = ALPHAS[sub - 7] as u32;
            a.color = (a.color & 0x00FF_FFFF) | (alpha << 24);
            true
        }
        18..=21 => {
            let rgb = COLOR_PRESETS[sub - 18].1;
            a.color = (a.color & 0xFF00_0000) | rgb;
            true
        }
        _ => false,
    }
}

// ---------- TaskbarCreated 消息 ----------
static TASKBAR_CREATED_MSG: AtomicU32 = AtomicU32::new(0);

pub unsafe fn init_messages() {
    let name = wide("TaskbarCreated");
    let msg = RegisterWindowMessageW(name.as_ptr());
    TASKBAR_CREATED_MSG.store(msg, Ordering::Relaxed);
}

pub fn taskbar_created_message() -> UINT {
    TASKBAR_CREATED_MSG.load(Ordering::Relaxed)
}
