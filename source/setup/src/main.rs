#![windows_subsystem = "windows"]
#![allow(non_snake_case)]

use std::ffi::c_void;
use std::fs;
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::ptr::{null, null_mut};
use std::sync::Mutex;

const APP_BYTES: &[u8] = include_bytes!("../../玻璃小组件.exe");
const PS1_BYTES: &[u8] = include_bytes!("../../显卡模式切换.ps1");

type BOOL = i32;
type DWORD = u32;
type UINT = u32;
type WPARAM = usize;
type LPARAM = isize;
type LRESULT = isize;
type HINSTANCE = *mut c_void;
type HWND = *mut c_void;
type HDC = *mut c_void;
type HGDIOBJ = *mut c_void;
type HBRUSH = *mut c_void;
type HFONT = *mut c_void;
type HCURSOR = *mut c_void;
type HICON = *mut c_void;
type HMENU = *mut c_void;
type LPCWSTR = *const u16;
type LPWSTR = *mut u16;

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct POINT {
    x: i32,
    y: i32,
}
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct RECT {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}
#[repr(C)]
struct MSG {
    hwnd: HWND,
    message: UINT,
    wparam: WPARAM,
    lparam: LPARAM,
    time: DWORD,
    pt: POINT,
    _private: DWORD,
}
type WNDPROC = Option<unsafe extern "system" fn(HWND, UINT, WPARAM, LPARAM) -> LRESULT>;
#[repr(C)]
struct WNDCLASSEXW {
    cbSize: UINT,
    style: UINT,
    lpfnWndProc: WNDPROC,
    cbClsExtra: i32,
    cbWndExtra: i32,
    hInstance: HINSTANCE,
    hIcon: HICON,
    hCursor: HCURSOR,
    hbrBackground: HBRUSH,
    lpszMenuName: LPCWSTR,
    lpszClassName: LPCWSTR,
    hIconSm: HICON,
}
#[repr(C)]
struct PAINTSTRUCT {
    hdc: HDC,
    fErase: BOOL,
    rcPaint: RECT,
    fRestore: BOOL,
    fIncUpdate: BOOL,
    rgbReserved: [u8; 32],
}
#[repr(C)]
struct BROWSEINFOW {
    hwndOwner: HWND,
    pidlRoot: *mut c_void,
    pszDisplayName: LPWSTR,
    lpszTitle: LPCWSTR,
    ulFlags: UINT,
    lpfn: *const c_void,
    lParam: LPARAM,
    iImage: i32,
}

#[link(name = "user32")]
unsafe extern "system" {
    fn RegisterClassExW(lpWndClass: *const WNDCLASSEXW) -> u16;
    fn CreateWindowExW(
        dwExStyle: DWORD,
        lpClassName: LPCWSTR,
        lpWindowName: LPCWSTR,
        dwStyle: DWORD,
        X: i32,
        Y: i32,
        nWidth: i32,
        nHeight: i32,
        hWndParent: HWND,
        hMenu: HMENU,
        hInstance: HINSTANCE,
        lpParam: *mut c_void,
    ) -> HWND;
    fn DefWindowProcW(hWnd: HWND, Msg: UINT, wParam: WPARAM, lParam: LPARAM) -> LRESULT;
    fn DestroyWindow(hWnd: HWND) -> BOOL;
    fn ShowWindow(hWnd: HWND, nCmdShow: i32) -> BOOL;
    fn UpdateWindow(hWnd: HWND) -> BOOL;
    fn GetMessageW(lpMsg: *mut MSG, hWnd: HWND, min: UINT, max: UINT) -> i32;
    fn TranslateMessage(lpMsg: *const MSG) -> BOOL;
    fn DispatchMessageW(lpMsg: *const MSG) -> LRESULT;
    fn PostQuitMessage(code: i32);
    fn BeginPaint(hWnd: HWND, lpPaint: *mut PAINTSTRUCT) -> HDC;
    fn EndPaint(hWnd: HWND, lpPaint: *const PAINTSTRUCT) -> BOOL;
    fn InvalidateRect(hWnd: HWND, rc: *const RECT, erase: BOOL) -> BOOL;
    fn GetClientRect(hWnd: HWND, rc: *mut RECT) -> BOOL;
    fn GetDC(hWnd: HWND) -> HDC;
    fn ReleaseDC(hWnd: HWND, hdc: HDC) -> i32;
    fn LoadCursorW(hinst: HINSTANCE, name: LPCWSTR) -> HCURSOR;
    fn SetCursor(cur: HCURSOR) -> HCURSOR;
    fn GetSystemMetrics(index: i32) -> i32;
    fn GetModuleHandleW(name: LPCWSTR) -> HINSTANCE;
    fn AdjustWindowRectEx(rc: *mut RECT, style: DWORD, menu: BOOL, exstyle: DWORD) -> BOOL;
    fn MessageBoxW(hwnd: HWND, text: LPCWSTR, caption: LPCWSTR, ty: UINT) -> i32;
    fn SetProcessDPIAware() -> BOOL;
    fn FillRect(hdc: HDC, rc: *const RECT, brush: HBRUSH) -> i32;
    fn DrawTextW(hdc: HDC, text: LPCWSTR, len: i32, rc: *mut RECT, fmt: UINT) -> i32;
}
#[link(name = "gdi32")]
unsafe extern "system" {
    fn SelectObject(hdc: HDC, obj: HGDIOBJ) -> HGDIOBJ;
    fn DeleteObject(obj: HGDIOBJ) -> BOOL;
    fn CreateSolidBrush(color: DWORD) -> HBRUSH;
    fn CreatePen(style: i32, width: i32, color: DWORD) -> HGDIOBJ;
    fn RoundRect(hdc: HDC, l: i32, t: i32, r: i32, b: i32, w: i32, h: i32) -> BOOL;
    fn CreateFontW(
        h: i32,
        w: i32,
        esc: i32,
        orient: i32,
        weight: i32,
        italic: DWORD,
        underline: DWORD,
        strike: DWORD,
        charset: DWORD,
        outprec: DWORD,
        clipprec: DWORD,
        quality: DWORD,
        pitch: DWORD,
        face: LPCWSTR,
    ) -> HFONT;
    fn SetBkMode(hdc: HDC, mode: i32) -> i32;
    fn SetTextColor(hdc: HDC, color: DWORD) -> DWORD;
    fn GetDeviceCaps(hdc: HDC, index: i32) -> i32;
}
#[link(name = "shell32")]
unsafe extern "system" {
    fn SHBrowseForFolderW(lpbi: *const BROWSEINFOW) -> *mut c_void;
    fn SHGetPathFromIDListW(pidl: *const c_void, pszPath: LPWSTR) -> BOOL;
}
#[link(name = "ole32")]
unsafe extern "system" {
    fn CoTaskMemFree(pv: *const c_void);
}
#[link(name = "advapi32")]
unsafe extern "system" {
    fn RegCreateKeyExW(
        hKey: *mut c_void,
        lpSubKey: LPCWSTR,
        Reserved: DWORD,
        lpClass: LPWSTR,
        dwOptions: DWORD,
        samDesired: DWORD,
        lpSecurityAttributes: *mut c_void,
        phkResult: *mut *mut c_void,
        lpdwDisposition: *mut DWORD,
    ) -> i32;
    fn RegSetValueExW(
        hKey: *mut c_void,
        lpValueName: LPCWSTR,
        Reserved: DWORD,
        dwType: DWORD,
        lpData: *const u8,
        cbData: DWORD,
    ) -> i32;
    fn RegCloseKey(hKey: *mut c_void) -> i32;
    fn RegOpenKeyExW(
        hKey: *mut c_void,
        lpSubKey: LPCWSTR,
        ulOptions: DWORD,
        samDesired: DWORD,
        phkResult: *mut *mut c_void,
    ) -> i32;
    fn RegDeleteValueW(hKey: *mut c_void, lpValueName: LPCWSTR) -> i32;
    fn RegDeleteTreeW(hKey: *mut c_void, lpSubKey: LPCWSTR) -> i32;
}

const WM_DESTROY: UINT = 0x0002;
const WM_PAINT: UINT = 0x000F;
const WM_CLOSE: UINT = 0x0010;
const WM_ERASEBKGND: UINT = 0x0014;
const WM_SETCURSOR: UINT = 0x0020;
const WM_MOUSEMOVE: UINT = 0x0200;
const WM_LBUTTONDOWN: UINT = 0x0201;

const WS_CAPTION: DWORD = 0x00C0_0000;
const WS_SYSMENU: DWORD = 0x0008_0000;
const SW_SHOW: i32 = 5;
const TRANSPARENT: i32 = 1;
const FW_BOLD: i32 = 700;
const FW_NORMAL: i32 = 400;
const ANTIALIASED_QUALITY: DWORD = 4;
const DT_LEFT: UINT = 0x0000;
const DT_CENTER: UINT = 0x0001;
const DT_VCENTER: UINT = 0x0004;
const DT_SINGLELINE: UINT = 0x0020;
const DT_NOPREFIX: UINT = 0x0800;
const DT_END_ELLIPSIS: UINT = 0x8000;
const IDC_ARROW: LPCWSTR = 32512 as LPCWSTR;
const IDC_HAND: LPCWSTR = 32649 as LPCWSTR;

const CW_DIP: i32 = 620;
const CH_DIP: i32 = 388;

static INSTALL_DIR: Mutex<Option<PathBuf>> = Mutex::new(None);
static mut HOVER_INSTALL: bool = false;
static mut HOVER_BROWSE: bool = false;
static mut HOVER_PATH: bool = false;
static mut INSTALLING: bool = false;

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn default_dir() -> PathBuf {
    if let Some(v) = std::env::var_os("LOCALAPPDATA") {
        return PathBuf::from(v).join("Programs").join("玻璃小组件");
    }
    if let Some(v) = std::env::var_os("USERPROFILE") {
        return PathBuf::from(v).join("Programs").join("玻璃小组件");
    }
    std::env::temp_dir().join("玻璃小组件")
}

fn current_dir() -> PathBuf {
    if let Ok(g) = INSTALL_DIR.lock() {
        if let Some(p) = g.as_ref() {
            return p.clone();
        }
    }
    default_dir()
}

fn set_current_dir(p: PathBuf) {
    if let Ok(mut g) = INSTALL_DIR.lock() {
        *g = Some(p);
    }
}

fn main() {
    unsafe {
        SetProcessDPIAware();
        set_current_dir(default_dir());
        let hinst = GetModuleHandleW(null());
        let cls = wide("FloatingToolsSetup");
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as UINT,
            style: 0,
            lpfnWndProc: Some(wndproc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinst,
            hIcon: null_mut(),
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            hbrBackground: null_mut(),
            lpszMenuName: null(),
            lpszClassName: cls.as_ptr(),
            hIconSm: null_mut(),
        };
        RegisterClassExW(&wc);
        let dpi = get_dpi();
        let sc = dpi as f32 / 96.0;
        let style = WS_CAPTION | WS_SYSMENU;
        let mut rc = RECT {
            left: 0,
            top: 0,
            right: (CW_DIP as f32 * sc).round() as i32,
            bottom: (CH_DIP as f32 * sc).round() as i32,
        };
        AdjustWindowRectEx(&mut rc, style, 0, 0);
        let ww = rc.right - rc.left;
        let wh = rc.bottom - rc.top;
        let sx = GetSystemMetrics(0);
        let sy = GetSystemMetrics(1);
        let x = ((sx - ww) / 2).max(0);
        let y = ((sy - wh) / 2).max(0);
        let hwnd = CreateWindowExW(
            0,
            cls.as_ptr(),
            wide("玻璃小组件 安装").as_ptr(),
            style,
            x,
            y,
            ww,
            wh,
            null_mut(),
            null_mut(),
            hinst,
            null_mut(),
        );
        if hwnd.is_null() {
            return;
        }
        ShowWindow(hwnd, SW_SHOW);
        UpdateWindow(hwnd);
        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

fn get_dpi() -> u32 {
    unsafe {
        let dc = GetDC(null_mut());
        let mut dpi = 96i32;
        if !dc.is_null() {
            let v = GetDeviceCaps(dc, 88);
            if v > 0 {
                dpi = v;
            }
            ReleaseDC(null_mut(), dc);
        }
        dpi as u32
    }
}

fn rgb(r: u8, g: u8, b: u8) -> DWORD {
    (r as DWORD) | ((g as DWORD) << 8) | ((b as DWORD) << 16)
}

unsafe fn font(dpi: u32, pt: i32, bold: bool, face: &str) -> HFONT {
    let h = -((pt * dpi as i32 + 36) / 72);
    CreateFontW(
        h,
        0,
        0,
        0,
        if bold { FW_BOLD } else { FW_NORMAL },
        0,
        0,
        0,
        1,
        0,
        0,
        ANTIALIASED_QUALITY,
        0,
        wide(face).as_ptr(),
    )
}

unsafe fn text(hdc: HDC, s: &str, f: HFONT, color: DWORD, mut rc: RECT, fmt: UINT) {
    let old = SelectObject(hdc, f);
    SetTextColor(hdc, color);
    SetBkMode(hdc, TRANSPARENT);
    let w = wide(s);
    DrawTextW(hdc, w.as_ptr(), -1, &mut rc, fmt);
    SelectObject(hdc, old);
}

unsafe fn round_rect(
    hdc: HDC,
    l: i32,
    t: i32,
    r: i32,
    b: i32,
    rad: i32,
    fill: DWORD,
    border: Option<(i32, DWORD)>,
) {
    let brush = CreateSolidBrush(fill);
    let pen = match border {
        Some((w, c)) => CreatePen(0, w, c),
        None => CreatePen(0, 1, fill),
    };
    let ob = SelectObject(hdc, brush);
    let op = SelectObject(hdc, pen);
    RoundRect(hdc, l, t, r, b, rad, rad);
    SelectObject(hdc, ob);
    SelectObject(hdc, op);
    DeleteObject(brush);
    DeleteObject(pen);
}

unsafe fn reg_set_sz(hkey: *mut c_void, name: &str, val: &str) {
    let n = wide(name);
    let v = wide(val);
    let _ = RegSetValueExW(
        hkey,
        n.as_ptr(),
        0,
        1, // REG_SZ
        v.as_ptr() as *const u8,
        (v.len() * 2) as DWORD,
    );
}

unsafe fn reg_set_dword(hkey: *mut c_void, name: &str, val: u32) {
    let n = wide(name);
    let v = val.to_le_bytes();
    let _ = RegSetValueExW(
        hkey,
        n.as_ptr(),
        0,
        4, // REG_DWORD
        v.as_ptr(),
        v.len() as DWORD,
    );
}

unsafe fn cleanup_legacy_registry() {
    let hkcu: *mut c_void = 0xFFFF_FFFF_8000_0001usize as *mut c_void;
    let run = wide("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
    let mut hkey: *mut c_void = null_mut();
    if RegOpenKeyExW(hkcu, run.as_ptr(), 0, 0x0002, &mut hkey) == 0 && !hkey.is_null() {
        let old_run = wide("悬浮窗小工具");
        let _ = RegDeleteValueW(hkey, old_run.as_ptr());
        RegCloseKey(hkey);
    }
    let old_un = wide("Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\悬浮窗小工具");
    let _ = RegDeleteTreeW(hkcu, old_un.as_ptr());
}

unsafe fn register_uninstall(dir: &PathBuf) {
    let hkcu: *mut c_void = 0xFFFF_FFFF_8000_0001usize as *mut c_void;
    let sub = wide("Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\玻璃小组件");
    let mut hkey: *mut c_void = null_mut();
    let rc = RegCreateKeyExW(
        hkcu,
        sub.as_ptr(),
        0,
        null_mut(),
        0,
        0x0002, // KEY_SET_VALUE
        null_mut(),
        &mut hkey,
        null_mut(),
    );
    if rc != 0 || hkey.is_null() {
        return;
    }
    let exe = dir.join("玻璃小组件.exe");
    let exe_s = exe.to_string_lossy().to_string();
    let dir_s = format!("{}\\", dir.to_string_lossy());
    let uninst = format!("\"{}\" --uninstall", exe_s);
    reg_set_sz(hkey, "DisplayName", "玻璃小组件");
    reg_set_sz(hkey, "DisplayVersion", "1.0.0");
    reg_set_sz(hkey, "Publisher", "玻璃小组件");
    reg_set_sz(hkey, "DisplayIcon", &exe_s);
    reg_set_sz(hkey, "InstallLocation", &dir_s);
    reg_set_sz(hkey, "UninstallString", &uninst);
    reg_set_sz(hkey, "QuietUninstallString", &uninst);
    reg_set_dword(hkey, "NoModify", 1);
    reg_set_dword(hkey, "NoRepair", 1);
    let size_kb = ((APP_BYTES.len() + PS1_BYTES.len()) / 1024 + 1) as u32;
    reg_set_dword(hkey, "EstimatedSize", size_kb);
    RegCloseKey(hkey);
}

unsafe fn pick_folder(hwnd: HWND) -> Option<PathBuf> {
    let title = wide("选择安装位置");
    let mut disp = [0u16; 260];
    let cur = current_dir();
    let cur_s = wide(&cur.to_string_lossy());
    let n = (cur_s.len() - 1).min(disp.len() - 1);
    disp[..n].copy_from_slice(&cur_s[..n]);
    let bi = BROWSEINFOW {
        hwndOwner: hwnd,
        pidlRoot: null_mut(),
        pszDisplayName: disp.as_mut_ptr(),
        lpszTitle: title.as_ptr(),
        ulFlags: 0x0001 | 0x0010 | 0x0040,
        lpfn: null(),
        lParam: 0,
        iImage: 0,
    };
    let pidl = SHBrowseForFolderW(&bi);
    if pidl.is_null() {
        return None;
    }
    let mut buf = [0u16; 520];
    let ok = SHGetPathFromIDListW(pidl, buf.as_mut_ptr());
    CoTaskMemFree(pidl);
    if ok == 0 {
        return None;
    }
    let len = buf.iter().position(|&c| c == 0).unwrap_or(0);
    if len == 0 {
        return None;
    }
    Some(PathBuf::from(String::from_utf16_lossy(&buf[..len])))
}

unsafe fn install(dir: &PathBuf) -> Result<PathBuf, String> {
    if dir.as_os_str().is_empty() {
        return Err("安装位置不能为空".to_string());
    }
    fs::create_dir_all(dir).map_err(|e| format!("创建安装目录失败: {}", e))?;

    let probe = dir.join(".write_probe");
    if fs::write(&probe, b"ok").is_err() {
        return Err(format!(
            "安装目录不可写：{}\n请选择当前用户有写入权限的目录（默认路径即可）。",
            dir.display()
        ));
    }
    let _ = fs::remove_file(&probe);

    for img in ["玻璃小组件.exe", "悬浮窗小工具.exe"] {
        let _ = Command::new("taskkill")
            .args(["/F", "/IM", img])
            .creation_flags(0x0800_0000)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
    std::thread::sleep(std::time::Duration::from_millis(250));

    let exe = dir.join("玻璃小组件.exe");
    fs::write(&exe, APP_BYTES).map_err(|e| format!("写入主程序失败: {}", e))?;
    fs::write(dir.join("显卡模式切换.ps1"), PS1_BYTES)
        .map_err(|e| format!("写入显卡脚本失败: {}", e))?;

    let cfg = dir.join("玻璃小组件.cfg");
    let old_cfg = dir.join("悬浮窗小工具.cfg");
    let cfg_src = if cfg.exists() { cfg.clone() } else { old_cfg };
    let mut lines: Vec<String> = fs::read_to_string(&cfg_src)
        .map(|t| {
            t.lines()
                .filter(|l| !l.trim().is_empty())
                .map(|l| l.to_string())
                .collect()
        })
        .unwrap_or_default();
    let mut found = false;
    for l in lines.iter_mut() {
        if let Some((k, _)) = l.split_once('=') {
            if k.trim() == "INTRO_DONE" {
                *l = "INTRO_DONE=0".to_string();
                found = true;
                break;
            }
        }
    }
    if !found {
        lines.push("INTRO_DONE=0".to_string());
    }
    fs::write(&cfg, format!("{}\n", lines.join("\n")))
        .map_err(|e| format!("写入配置失败: {}", e))?;

    cleanup_legacy_registry();
    register_uninstall(&dir);
    Ok(exe)
}

unsafe fn layout(dpi: u32) -> (RECT, RECT, RECT) {
    let s = dpi as f32 / 96.0;
    let px = |v: i32| (v as f32 * s).round() as i32;
    let path = RECT {
        left: px(32),
        top: px(276),
        right: px(464),
        bottom: px(322),
    };
    let browse = RECT {
        left: px(476),
        top: px(276),
        right: px(588),
        bottom: px(322),
    };
    let btn = RECT {
        left: px(432),
        top: px(338),
        right: px(588),
        bottom: px(382),
    };
    (path, browse, btn)
}

unsafe fn do_click(hwnd: HWND, mx: i32, my: i32) {
    if *(&raw const INSTALLING) {
        return;
    }
    let dpi = get_dpi();
    let (path, browse, btn) = layout(dpi);
    let inside = |r: &RECT| mx >= r.left && mx <= r.right && my >= r.top && my <= r.bottom;
    if inside(&browse) || inside(&path) {
        if let Some(p) = pick_folder(hwnd) {
            set_current_dir(p);
            InvalidateRect(hwnd, null(), 0);
        }
        return;
    }
    if inside(&btn) {
        *(&raw mut INSTALLING) = true;
        let dir = current_dir();
        match install(&dir) {
            Ok(exe) => {
                MessageBoxW(
                    hwnd,
                    wide("安装完成，已就绪。\n\n快速上手：\n· 屏幕右侧悬浮窗：右键打开设置菜单（任务栏透明 / 桌面整理 / 开机自启）\n· 桌面空白处右键：实用功能（新建格子 / 一键整理 / 隐藏桌面图标）\n· Ctrl+Alt+D：隐藏 / 显示所有桌面格子\n\n点击「确定」后将启动程序，并自动打开「首次使用引导」带你逐项了解全部功能。").as_ptr(),
                    wide("玻璃小组件 安装完成").as_ptr(),
                    0x40, // MB_ICONINFORMATION
                );
                let _ = Command::new(&exe).spawn();
                DestroyWindow(hwnd);
            }
            Err(e) => {
                *(&raw mut INSTALLING) = false;
                MessageBoxW(
                    hwnd,
                    wide(&format!("安装失败：\n\n{}", e)).as_ptr(),
                    wide("玻璃小组件 安装").as_ptr(),
                    0x10,
                );
                InvalidateRect(hwnd, null(), 0);
            }
        }
    }
}

unsafe extern "system" fn wndproc(
    hwnd: HWND,
    msg: UINT,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = std::mem::zeroed();
            let hdc = BeginPaint(hwnd, &mut ps);
            paint(hwnd, hdc);
            EndPaint(hwnd, &ps);
            0
        }
        WM_ERASEBKGND => 1,
        WM_MOUSEMOVE => {
            let mx = (lparam & 0xffff) as i16 as i32;
            let my = ((lparam >> 16) & 0xffff) as i16 as i32;
            let dpi = get_dpi();
            let (path, browse, btn) = layout(dpi);
            let inside = |r: &RECT| mx >= r.left && mx <= r.right && my >= r.top && my <= r.bottom;
            let hi = inside(&btn);
            let hb = inside(&browse);
            let hp = inside(&path);
            if hi != *(&raw const HOVER_INSTALL)
                || hb != *(&raw const HOVER_BROWSE)
                || hp != *(&raw const HOVER_PATH)
            {
                *(&raw mut HOVER_INSTALL) = hi;
                *(&raw mut HOVER_BROWSE) = hb;
                *(&raw mut HOVER_PATH) = hp;
                InvalidateRect(hwnd, null(), 0);
            }
            let cur = LoadCursorW(null_mut(), if hi || hb || hp { IDC_HAND } else { IDC_ARROW });
            SetCursor(cur);
            0
        }
        WM_SETCURSOR => {
            let cur = LoadCursorW(
                null_mut(),
                if *(&raw const HOVER_INSTALL)
                    || *(&raw const HOVER_BROWSE)
                    || *(&raw const HOVER_PATH)
                {
                    IDC_HAND
                } else {
                    IDC_ARROW
                },
            );
            SetCursor(cur);
            1
        }
        WM_LBUTTONDOWN => {
            let mx = (lparam & 0xffff) as i16 as i32;
            let my = ((lparam >> 16) & 0xffff) as i16 as i32;
            do_click(hwnd, mx, my);
            0
        }
        WM_CLOSE => {
            DestroyWindow(hwnd);
            0
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

unsafe fn paint(hwnd: HWND, hdc: HDC) {
    let mut rc = RECT::default();
    GetClientRect(hwnd, &mut rc);
    let w = rc.right;
    let h = rc.bottom;
    let dpi = get_dpi();
    let s = dpi as f32 / 96.0;
    let px = |v: i32| (v as f32 * s).round() as i32;
    let ink = rgb(30, 34, 48);
    let muted = rgb(105, 110, 125);

    let bg = CreateSolidBrush(rgb(247, 249, 253));
    let full = RECT {
        left: 0,
        top: 0,
        right: w,
        bottom: h,
    };
    FillRect(hdc, &full, bg);
    DeleteObject(bg);

    round_rect(
        hdc,
        px(26),
        px(22),
        px(38),
        px(84),
        px(6),
        rgb(47, 107, 255),
        Some((px(2), ink)),
    );

    let f_big = font(dpi, 24, true, "Microsoft YaHei UI");
    text(
        hdc,
        "玻璃小组件",
        f_big,
        ink,
        RECT {
            left: px(52),
            top: px(18),
            right: px(560),
            bottom: px(64),
        },
        DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
    );
    DeleteObject(f_big as HGDIOBJ);

    let f_sub = font(dpi, 10, false, "Microsoft YaHei UI");
    text(
        hdc,
        "桌面效率工具箱：系统监控 · 任务栏透明 · 桌面格子整理 · 显卡模式切换",
        f_sub,
        muted,
        RECT {
            left: px(54),
            top: px(62),
            right: px(600),
            bottom: px(88),
        },
        DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
    );
    DeleteObject(f_sub as HGDIOBJ);

    // 功能简介卡片
    round_rect(
        hdc,
        px(30),
        px(98),
        px(590),
        px(250),
        px(12),
        rgb(255, 255, 255),
        Some((px(1), rgb(214, 221, 235))),
    );
    let f_ftitle = font(dpi, 10, true, "Microsoft YaHei UI");
    text(
        hdc,
        "安装后你将获得",
        f_ftitle,
        ink,
        RECT {
            left: px(48),
            top: px(104),
            right: px(560),
            bottom: px(126),
        },
        DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
    );
    DeleteObject(f_ftitle as HGDIOBJ);
    let f_feat = font(dpi, 9, false, "Microsoft YaHei UI");
    let feats: [(&str, &str); 4] = [
        ("系统监控", "实时 CPU / 内存 / 显卡 / 显存占用，可拖动、贴边自动收起"),
        ("任务栏透明", "Win11 任务栏多种状态的毛玻璃 / 透明 / 亚克力外观"),
        ("桌面格子整理", "图标收纳、拖入拖出、磁吸对齐、映射文件夹、一键整理"),
        ("快捷操作", "独显/核显切换、休眠、关屏；桌面空白右键「实用功能」"),
    ];
    for (i, (name, desc)) in feats.iter().enumerate() {
        let y = 134 + i as i32 * 27;
        round_rect(
            hdc,
            px(48),
            px(y + 8),
            px(54),
            px(y + 14),
            px(3),
            rgb(47, 107, 255),
            None,
        );
        let f_name = font(dpi, 9, true, "Microsoft YaHei UI");
        text(
            hdc,
            name,
            f_name,
            ink,
            RECT {
                left: px(62),
                top: px(y),
                right: px(140),
                bottom: px(y + 24),
            },
            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
        );
        DeleteObject(f_name as HGDIOBJ);
        text(
            hdc,
            desc,
            f_feat,
            muted,
            RECT {
                left: px(140),
                top: px(y),
                right: px(582),
                bottom: px(y + 24),
            },
            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX | DT_END_ELLIPSIS,
        );
    }
    DeleteObject(f_feat as HGDIOBJ);

    let f_label = font(dpi, 11, true, "Microsoft YaHei UI");
    text(
        hdc,
        "安装位置",
        f_label,
        ink,
        RECT {
            left: px(32),
            top: px(250),
            right: px(200),
            bottom: px(274),
        },
        DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
    );
    DeleteObject(f_label as HGDIOBJ);

    let (path, browse, btn) = layout(dpi);

    round_rect(
        hdc,
        path.left,
        path.top,
        path.right,
        path.bottom,
        px(10),
        rgb(255, 255, 255),
        Some((
            px(2),
            if *(&raw const HOVER_PATH) {
                rgb(47, 107, 255)
            } else {
                ink
            },
        )),
    );
    let dir_text = current_dir().to_string_lossy().to_string();
    let f_path = font(dpi, 10, false, "Microsoft YaHei UI");
    text(
        hdc,
        &dir_text,
        f_path,
        ink,
        RECT {
            left: path.left + px(12),
            top: path.top,
            right: path.right - px(10),
            bottom: path.bottom,
        },
        DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX | DT_END_ELLIPSIS,
    );
    DeleteObject(f_path as HGDIOBJ);

    round_rect(
        hdc,
        browse.left,
        browse.top,
        browse.right,
        browse.bottom,
        px(10),
        if *(&raw const HOVER_BROWSE) {
            rgb(225, 236, 255)
        } else {
            rgb(255, 255, 255)
        },
        Some((px(2), ink)),
    );
    let f_btn2 = font(dpi, 11, true, "Microsoft YaHei UI");
    text(
        hdc,
        "浏览...",
        f_btn2,
        ink,
        RECT {
            left: browse.left,
            top: browse.top,
            right: browse.right,
            bottom: browse.bottom,
        },
        DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
    );
    DeleteObject(f_btn2 as HGDIOBJ);

    round_rect(
        hdc,
        btn.left + px(4),
        btn.top + px(4),
        btn.right + px(4),
        btn.bottom + px(4),
        px(14),
        ink,
        Some((px(1), ink)),
    );
    round_rect(
        hdc,
        btn.left,
        btn.top,
        btn.right,
        btn.bottom,
        px(14),
        if *(&raw const HOVER_INSTALL) {
            rgb(92, 140, 255)
        } else {
            rgb(47, 107, 255)
        },
        Some((px(2), ink)),
    );
    let f_btn = font(dpi, 12, true, "Microsoft YaHei UI");
    text(
        hdc,
        "安装并开始使用",
        f_btn,
        rgb(255, 255, 255),
        RECT {
            left: btn.left,
            top: btn.top,
            right: btn.right,
            bottom: btn.bottom,
        },
        DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
    );
    DeleteObject(f_btn as HGDIOBJ);

    let f_hint = font(dpi, 9, false, "Microsoft YaHei UI");
    text(
        hdc,
        "提示：默认装在当前用户目录，无需管理员权限；配置与数据保存在安装目录，请选择可写文件夹。安装完成后将自动打开首次使用引导。",
        f_hint,
        muted,
        RECT {
            left: px(32),
            top: px(338),
            right: px(424),
            bottom: px(382),
        },
        DT_LEFT | DT_VCENTER | 0x0010 | DT_NOPREFIX, // DT_WORDBREAK
    );
    DeleteObject(f_hint as HGDIOBJ);
}
