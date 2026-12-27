#![allow(non_snake_case)]

//! 玻璃小组件 - 系统监控模块 (Rust / 原生 Win32)
//! 实时显示 CPU / 内存 / GPU / 显存 占用率；
//! 窗口可任意拖动，靠近屏幕边缘时自动折叠成小标签，鼠标悬停/点击即可展开；
//! 鼠标右键弹出菜单可退出。
//!
//! 零外部依赖：直接 FFI 调 Win32 / GDI / NVML；无 N 卡/核显模式时回退到 Windows GPU 性能计数器（DXGI + PDH）。

use std::ffi::c_void;
use std::mem::{size_of, zeroed};
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicIsize, AtomicPtr, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

// ---------- 基础类型 ----------
type BOOL = i32;
type DWORD = u32;
type UINT = u32;
type WPARAM = usize;
type LPARAM = isize;
type LRESULT = isize;
type HINSTANCE = *mut c_void;
type HMODULE = *mut c_void;
type HWND = *mut c_void;
type HDC = *mut c_void;
type HBITMAP = *mut c_void;
type HGDIOBJ = *mut c_void;
type HBRUSH = *mut c_void;
type HFONT = *mut c_void;
type HMENU = *mut c_void;
type HICON = *mut c_void;
type HCURSOR = *mut c_void;
type HMONITOR = *mut c_void;
type LPCWSTR = *const u16;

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
struct SIZE {
    cx: i32,
    cy: i32,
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
struct MONITORINFO {
    cbSize: DWORD,
    rcMonitor: RECT,
    rcWork: RECT,
    dwFlags: DWORD,
}

#[repr(C)]
struct BLENDFUNCTION {
    BlendOp: u8,
    BlendFlags: u8,
    SourceConstantAlpha: u8,
    AlphaFormat: u8,
}

#[repr(C)]
struct BITMAPINFOHEADER {
    biSize: u32,
    biWidth: i32,
    biHeight: i32,
    biPlanes: u16,
    biBitCount: u16,
    biCompression: u32,
    biSizeImage: u32,
    biXPelsPerMeter: i32,
    biYPelsPerMeter: i32,
    biClrUsed: u32,
    biClrImportant: u32,
}

#[repr(C)]
struct BITMAPINFO {
    bmiHeader: BITMAPINFOHEADER,
    bmiColors: [u32; 1],
}

#[repr(C)]
struct FILETIME {
    dwLowDateTime: u32,
    dwHighDateTime: u32,
}

#[repr(C)]
struct MEMORYSTATUSEX {
    dwLength: DWORD,
    dwMemoryLoad: DWORD,
    ullTotalPhys: u64,
    ullAvailPhys: u64,
    ullTotalPageFile: u64,
    ullAvailPageFile: u64,
    ullTotalVirtual: u64,
    ullAvailVirtual: u64,
    ullAvailExtendedVirtual: u64,
}

#[repr(C)]
struct TRACKMOUSEEVENT {
    cbSize: DWORD,
    dwFlags: DWORD,
    hwndTrack: HWND,
    dwHoverTime: DWORD,
}

#[repr(C)]
struct NvmlUtil {
    gpu: u32,
    memory: u32,
}

#[repr(C)]
struct NvmlMem {
    total: u64,
    free: u64,
    used: u64,
}

// ---------- Win32 FFI ----------
#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetModuleHandleW(lpModuleName: LPCWSTR) -> HMODULE;
    fn LoadLibraryW(lpLibFileName: LPCWSTR) -> HMODULE;
    fn GetProcAddress(hModule: HMODULE, lpProcName: *const u8) -> *const c_void;
    fn GetSystemTimes(
        lpIdleTime: *mut FILETIME,
        lpKernelTime: *mut FILETIME,
        lpUserTime: *mut FILETIME,
    ) -> BOOL;
    fn GlobalMemoryStatusEx(lpBuffer: *mut MEMORYSTATUSEX) -> BOOL;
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
    fn ShowWindow(hWnd: HWND, nCmdShow: i32) -> BOOL;
    fn SetTimer(hWnd: HWND, nIDEvent: usize, uElapse: UINT, lpTimerFunc: *const c_void) -> usize;
    fn KillTimer(hWnd: HWND, uIDEvent: usize) -> BOOL;
    fn GetMessageW(lpMsg: *mut MSG, hWnd: HWND, wMsgFilterMin: UINT, wMsgFilterMax: UINT) -> i32;
    fn TranslateMessage(lpMsg: *const MSG) -> BOOL;
    fn DispatchMessageW(lpMsg: *const MSG) -> LRESULT;
    fn PostQuitMessage(nExitCode: i32);
    fn PostMessageW(hWnd: HWND, Msg: UINT, wParam: WPARAM, lParam: LPARAM) -> BOOL;
    fn DestroyWindow(hWnd: HWND) -> BOOL;
    fn GetCursorPos(lpPoint: *mut POINT) -> BOOL;
    fn GetWindowRect(hWnd: HWND, lpRect: *mut RECT) -> BOOL;
    fn SetCapture(hWnd: HWND) -> HWND;
    fn ReleaseCapture() -> BOOL;
    fn UpdateLayeredWindow(
        hwnd: HWND,
        hdcDst: HDC,
        pptDst: *const POINT,
        psize: *const SIZE,
        hdcSrc: HDC,
        pptSrc: *const POINT,
        crKey: u32,
        pblend: *const BLENDFUNCTION,
        dwFlags: DWORD,
    ) -> BOOL;
    fn CreatePopupMenu() -> HMENU;
    fn AppendMenuW(hMenu: HMENU, uFlags: UINT, uIDNewItem: usize, lpNewItem: LPCWSTR) -> BOOL;
    fn TrackPopupMenu(
        hMenu: HMENU,
        uFlags: UINT,
        x: i32,
        y: i32,
        nReserved: i32,
        hWnd: HWND,
        prcRect: *const RECT,
    ) -> BOOL;
    fn DestroyMenu(hMenu: HMENU) -> BOOL;
    fn SetForegroundWindow(hWnd: HWND) -> BOOL;
    fn MonitorFromPoint(pt: POINT, dwFlags: DWORD) -> HMONITOR;
    fn GetMonitorInfoW(hMonitor: HMONITOR, lpmi: *mut MONITORINFO) -> BOOL;
    fn TrackMouseEvent(lpEventTrack: *mut TRACKMOUSEEVENT) -> BOOL;
    fn GetDpiForWindow(hwnd: HWND) -> UINT;
    fn SetProcessDpiAwarenessContext(value: *mut c_void) -> BOOL;
    fn LoadCursorW(hInstance: HINSTANCE, lpCursorName: LPCWSTR) -> HCURSOR;
    fn GetDC(hWnd: HWND) -> HDC;
    fn ReleaseDC(hWnd: HWND, hdc: HDC) -> i32;
    fn GetSystemMetrics(nIndex: i32) -> i32;
    fn SetWindowDisplayAffinity(hWnd: HWND, dwAffinity: DWORD) -> BOOL;
}

#[link(name = "gdi32")]
unsafe extern "system" {
    fn CreateCompatibleDC(hdc: HDC) -> HDC;
    fn DeleteDC(hdc: HDC) -> BOOL;
    fn CreateDIBSection(
        hdc: HDC,
        pbmi: *const BITMAPINFO,
        usage: UINT,
        ppvBits: *mut *mut c_void,
        hSection: *mut c_void,
        offset: DWORD,
    ) -> HBITMAP;
    fn SelectObject(hdc: HDC, h: HGDIOBJ) -> HGDIOBJ;
    fn DeleteObject(h: HGDIOBJ) -> BOOL;
    fn CreateFontW(
        cHeight: i32,
        cWidth: i32,
        cEscapement: i32,
        cOrientation: i32,
        cWeight: i32,
        bItalic: DWORD,
        bUnderline: DWORD,
        bStrikeOut: DWORD,
        iCharSet: DWORD,
        iOutPrecision: DWORD,
        iClipPrecision: DWORD,
        iQuality: DWORD,
        iPitchAndFamily: DWORD,
        pszFaceName: LPCWSTR,
    ) -> HFONT;
    fn SetBkMode(hdc: HDC, mode: i32) -> i32;
    fn SetTextColor(hdc: HDC, color: u32) -> u32;
    fn FillRect(hdc: HDC, lprc: *const RECT, hbr: HBRUSH) -> i32;
    fn RoundRect(
        hdc: HDC,
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
        width: i32,
        height: i32,
    ) -> BOOL;
    fn CreateSolidBrush(color: u32) -> HBRUSH;
    fn GetStockObject(i: i32) -> HGDIOBJ;
    fn DrawTextW(hdc: HDC, lpchText: LPCWSTR, cchText: i32, lprc: *mut RECT, format: UINT) -> i32;
    fn BitBlt(
        hdcDest: HDC,
        x: i32,
        y: i32,
        cx: i32,
        cy: i32,
        hdcSrc: HDC,
        x1: i32,
        y1: i32,
        rop: DWORD,
    ) -> BOOL;
}

// ---------- DXGI / PDH（核显 / 非 NVIDIA 回退） ----------
#[repr(C)]
#[derive(Clone, Copy)]
struct Guid {
    data1: u32,
    data2: u16,
    data3: u16,
    data4: [u8; 8],
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Luid {
    low: u32,
    high: i32,
}

#[repr(C)]
struct DxgiAdapterDesc1 {
    description: [u16; 128],
    vendor_id: u32,
    device_id: u32,
    subsys_id: u32,
    revision: u32,
    dedicated_video_memory: usize,
    dedicated_system_memory: usize,
    shared_system_memory: usize,
    adapter_luid: Luid,
    flags: u32,
}

#[repr(C)]
struct PdhFmtValue {
    status: u32,
    _pad: u32,
    double_value: f64,
}

#[repr(C)]
struct PdhItemW {
    name: *mut u16,
    value: PdhFmtValue,
}

#[link(name = "dxgi")]
unsafe extern "system" {
    fn CreateDXGIFactory1(riid: *const Guid, factory: *mut *mut c_void) -> i32;
}

#[link(name = "pdh")]
unsafe extern "system" {
    fn PdhOpenQueryW(dszDataSource: LPCWSTR, dwUserData: usize, phQuery: *mut *mut c_void) -> i32;
    fn PdhAddEnglishCounterW(
        hQuery: *mut c_void,
        szFullCounterPath: LPCWSTR,
        dwUserData: usize,
        phCounter: *mut *mut c_void,
    ) -> i32;
    fn PdhCollectQueryData(hQuery: *mut c_void) -> i32;
    fn PdhGetFormattedCounterArrayW(
        hCounter: *mut c_void,
        dwFormat: u32,
        lpdwBufferSize: *mut u32,
        lpdwItemCount: *mut u32,
        itemBuffer: *mut c_void,
    ) -> i32;
    fn PdhCloseQuery(hQuery: *mut c_void) -> i32;
}

const PDH_FMT_DOUBLE: u32 = 0x0000_0200;
const PDH_MORE_DATA: i32 = 0x8000_07D2u32 as i32;

struct HwAdapter {
    luid_token: String,
    total_memory: f64,
}

unsafe fn enumerate_hw_adapters() -> Vec<HwAdapter> {
    type EnumAdapters1Fn =
        unsafe extern "system" fn(*mut c_void, u32, *mut *mut c_void) -> i32;
    type GetDesc1Fn = unsafe extern "system" fn(*mut c_void, *mut DxgiAdapterDesc1) -> i32;
    type ReleaseFn = unsafe extern "system" fn(*mut c_void) -> u32;

    let mut out = Vec::new();
    let iid = Guid {
        data1: 0x770aae78,
        data2: 0xf26f,
        data3: 0x4dba,
        data4: [0xa8, 0x29, 0x25, 0x3c, 0x83, 0xd1, 0xb3, 0x87],
    };
    let mut factory: *mut c_void = null_mut();
    if CreateDXGIFactory1(&iid, &mut factory) < 0 || factory.is_null() {
        return out;
    }
    let factory_vtbl =
        (*(factory as *const *mut c_void)) as *const *const c_void;
    let enum_adapters: EnumAdapters1Fn =
        std::mem::transmute(*factory_vtbl.add(12));
    for i in 0..16u32 {
        let mut adapter: *mut c_void = null_mut();
        if enum_adapters(factory, i, &mut adapter) < 0 || adapter.is_null() {
            break;
        }
        let avtbl = (*(adapter as *const *mut c_void)) as *const *const c_void;
        let get_desc1: GetDesc1Fn = std::mem::transmute(*avtbl.add(10));
        let release: ReleaseFn = std::mem::transmute(*avtbl.add(2));
        let mut desc: DxgiAdapterDesc1 = zeroed();
        if get_desc1(adapter, &mut desc) >= 0 && (desc.flags & 2) == 0 {
            let luid_token = format!(
                "luid_0x{:08x}_0x{:08x}",
                desc.adapter_luid.high as u32, desc.adapter_luid.low
            );
            let total = (desc.dedicated_video_memory + desc.shared_system_memory) as f64;
            out.push(HwAdapter {
                luid_token,
                total_memory: total,
            });
        }
        release(adapter);
    }
    let release_factory: ReleaseFn =
        std::mem::transmute(*factory_vtbl.add(2));
    release_factory(factory);
    out
}

fn engine_key(name: &str) -> &str {
    if let Some(rest) = name.strip_prefix("pid_") {
        if let Some(pos) = rest.find('_') {
            return &rest[pos + 1..];
        }
    }
    name
}

unsafe fn pdh_array(counter: *mut c_void) -> Vec<(String, f64)> {
    let mut out = Vec::new();
    let mut size: u32 = 0;
    let mut count: u32 = 0;
    let mut st = PdhGetFormattedCounterArrayW(
        counter,
        PDH_FMT_DOUBLE,
        &mut size,
        &mut count,
        null_mut(),
    );
    if st != PDH_MORE_DATA && st != 0 {
        return out;
    }
    if size == 0 || count == 0 {
        return out;
    }
    let mut buf: Vec<u64> = vec![0u64; ((size as usize + 7) / 8) as usize];
    st = PdhGetFormattedCounterArrayW(
        counter,
        PDH_FMT_DOUBLE,
        &mut size,
        &mut count,
        buf.as_mut_ptr() as *mut c_void,
    );
    if st != 0 {
        return out;
    }
    let stride = size_of::<PdhItemW>();
    for i in 0..count as usize {
        let off = i * stride;
        if off + stride > buf.len() * 8 {
            break;
        }
        let item = &*(buf.as_ptr().add(0) as *const u8).add(off).cast::<PdhItemW>();
        if item.name.is_null() {
            continue;
        }
        let mut len = 0usize;
        while *item.name.add(len) != 0 {
            len += 1;
        }
        let name = String::from_utf16_lossy(std::slice::from_raw_parts(item.name, len));
        let val = if item.value.status == 0 || item.value.status == 1 {
            item.value.double_value
        } else {
            0.0
        };
        out.push((name, val));
    }
    out
}

struct PdhGpu {
    query: *mut c_void,
    c_util: *mut c_void,
    c_ded: *mut c_void,
    c_shared: *mut c_void,
    adapters: Vec<HwAdapter>,
}

impl PdhGpu {
    unsafe fn new() -> Option<PdhGpu> {
        let mut query: *mut c_void = null_mut();
        if PdhOpenQueryW(null(), 0, &mut query) != 0 || query.is_null() {
            return None;
        }
        let mut c_util: *mut c_void = null_mut();
        let mut c_ded: *mut c_void = null_mut();
        let mut c_shared: *mut c_void = null_mut();
        let paths = [
            r"\GPU Engine(*)\Utilization Percentage",
            r"\GPU Adapter Memory(*)\Dedicated Usage",
            r"\GPU Adapter Memory(*)\Shared Usage",
        ];
        let counters = [&mut c_util as *mut *mut c_void, &mut c_ded, &mut c_shared];
        for i in 0..3 {
            let w = wide(paths[i]);
            if PdhAddEnglishCounterW(query, w.as_ptr(), 0, counters[i]) != 0 {
                PdhCloseQuery(query);
                return None;
            }
        }
        let adapters = enumerate_hw_adapters();
        if PdhCollectQueryData(query) != 0 {
            PdhCloseQuery(query);
            return None;
        }
        Some(PdhGpu {
            query,
            c_util,
            c_ded,
            c_shared,
            adapters,
        })
    }

    fn adapter_matches(&self, name: &str) -> bool {
        if self.adapters.is_empty() {
            return true;
        }
        // PDH 实例名里的 LUID 十六进制是大写，DXGI 生成的 token 是小写，需忽略大小写
        let lower = name.to_ascii_lowercase();
        self.adapters.iter().any(|a| lower.contains(&a.luid_token))
    }

    unsafe fn query(&mut self) -> (Option<f32>, Option<f32>) {
        if PdhCollectQueryData(self.query) != 0 {
            return (None, None);
        }
        let util_items = pdh_array(self.c_util);
        let ded_items = pdh_array(self.c_ded);
        let shared_items = pdh_array(self.c_shared);

        // 同一计算引擎上多进程的利用率累加，取最忙引擎作为 GPU 总利用率
        let mut eng: std::collections::HashMap<String, f64> = std::collections::HashMap::new();
        let mut had_util = false;
        for (name, val) in util_items.iter() {
            if !self.adapter_matches(name) {
                continue;
            }
            if *val > 0.0 && *val <= 10000.0 {
                had_util = true;
                *eng.entry(engine_key(name).to_string()).or_insert(0.0) += *val;
            }
        }
        let max_util = eng.values().cloned().fold(0.0f64, f64::max);

        let mut used = 0.0f64;
        for (name, val) in ded_items.iter().chain(shared_items.iter()) {
            if self.adapter_matches(name) && *val > 0.0 {
                used += *val;
            }
        }
        let total_mem: f64 = self.adapters.iter().map(|a| a.total_memory).sum();
        let mem_pct = if total_mem > 0.0 && !self.adapters.is_empty() {
            Some((used / total_mem * 100.0).clamp(0.0, 100.0) as f32)
        } else {
            None
        };
        let gpu_pct = if !self.adapters.is_empty() || had_util {
            Some(max_util.clamp(0.0, 100.0) as f32)
        } else {
            None
        };
        (gpu_pct, mem_pct)
    }
}

impl Drop for PdhGpu {
    fn drop(&mut self) {
        unsafe {
            if !self.query.is_null() {
                PdhCloseQuery(self.query);
            }
        }
    }
}

// ---------- 常量 ----------
const WS_POPUP: DWORD = 0x8000_0000;
const WS_EX_LAYERED: DWORD = 0x0008_0000;
const WS_EX_TOPMOST: DWORD = 0x0000_0008;
const WS_EX_TOOLWINDOW: DWORD = 0x0000_0080;
const SW_SHOWNOACTIVATE: i32 = 4;

const WM_DESTROY: UINT = 0x0002;
const WM_CLOSE: UINT = 0x0010;
const WM_PAINT: UINT = 0x000F;
const WM_ERASEBKGND: UINT = 0x0014;
const WM_TIMER: UINT = 0x0113;
const WM_MOUSEMOVE: UINT = 0x0200;
const WM_LBUTTONDOWN: UINT = 0x0201;
const WM_LBUTTONUP: UINT = 0x0202;
const WM_RBUTTONUP: UINT = 0x0205;
const WM_CAPTURECHANGED: UINT = 0x0215;
const WM_MOUSELEAVE: UINT = 0x02A3;
const WM_NULL: UINT = 0x0000;

const TME_LEAVE: DWORD = 0x0000_0002;

const DT_CENTER: UINT = 0x0000_0001;
const DT_RIGHT: UINT = 0x0000_0002;
const DT_VCENTER: UINT = 0x0000_0004;
const DT_SINGLELINE: UINT = 0x0000_0020;

const TPM_RIGHTBUTTON: UINT = 0x0002;
const TPM_RETURNCMD: UINT = 0x0100;

const TRANSPARENT: i32 = 1;
const NULL_PEN: i32 = 8;
const FW_BOLD: i32 = 700;
const FW_NORMAL: i32 = 400;
const ANTIALIASED_QUALITY: DWORD = 4;
const DIB_RGB_COLORS: UINT = 0;

const ULW_ALPHA: DWORD = 0x02;
const AC_SRC_OVER: u8 = 0;
const AC_SRC_ALPHA: u8 = 1;

const MONITOR_DEFAULTTONEAREST: DWORD = 2;

// ---------- UI 配置 ----------
const EXPANDED_W: i32 = 264;
const EXPANDED_H: i32 = 228;
const TAB_W: i32 = 14;
const TAB_LONG: i32 = 96;
const COLLAPSE_DIST: i32 = 40;

// 展开面板文字与布局
const FONT_TITLE: i32 = 12;
const FONT_TEXT: i32 = 11;
const TITLE_CY: i32 = 20;
const ROW_TOP: f32 = 42.0;
const ROW_H: f32 = 44.0;
const ROW_LABEL_H: i32 = 26;
const BAR_TOP_OFF: f32 = 28.0;
const BAR_H: f32 = 14.0;
const BAR_R: f32 = 7.0;
const PAD_X: i32 = 16;
const LEAVE_MS: UINT = 1500;
const REFRESH_MS: UINT = 500;
const ROUND_R: f32 = 18.0;
const ROUND_TAB_R: f32 = 8.0;
const WINDOW_ALPHA: f32 = 0.94;

const TIMER_REFRESH: usize = 1;
const TIMER_LEAVE: usize = 2;
const TIMER_ANIM: usize = 3;
const WM_MONITOR_MENU: UINT = 0x800A;
const WM_MONITOR_CLOSED: UINT = 0x800B;
const WM_GUIDE_HOLD: UINT = 0x800C;
const WM_GUIDE_EXPAND: UINT = 0x800D;
const WM_CLEAN_DONE: UINT = 0x800E;
const CLEAN_BTN_L: i32 = 8;
const CLEAN_BTN_R: i32 = 64;
const CLEAN_BTN_T: i32 = 4;
const CLEAN_BTN_B: i32 = 36;
const CLEAN_PILL_X1: f32 = 12.0;
const CLEAN_PILL_Y1: f32 = 8.0;
const CLEAN_PILL_X2: f32 = 60.0;
const CLEAN_PILL_Y2: f32 = 32.0;
const CLEAN_STATUS_MS: u64 = 2500;
const AUTO_CLEAN_MEM_PCT: f32 = 90.0;
const AUTO_CLEAN_COOLDOWN_SECS: u64 = 300;

const SRCCOPY: DWORD = 0x00CC0020;
const WDA_EXCLUDEFROMCAPTURE: DWORD = 0x00000011;
const SM_XVIRTUALSCREEN: i32 = 76;
const SM_YVIRTUALSCREEN: i32 = 77;
const SM_CXVIRTUALSCREEN: i32 = 78;
const SM_CYVIRTUALSCREEN: i32 = 79;
const CAP_PAD: i32 = 24;

// COLORREF: 0x00BBGGRR
const fn rgb(c: u32) -> u32 {
    ((c >> 16) & 0xff) | (c & 0xff00) | ((c & 0xff) << 16)
}

const BG: u32 = rgb(0x17171f);
const TRACK: u32 = rgb(0x2a2a3a);
const TEXT: u32 = rgb(0xe8e8ef);
const MUTED: u32 = rgb(0x9a9ab0);

const ROWS: [(&str, &str, u32); 4] = [
    ("cpu", "CPU", rgb(0x4fc3f7)),
    ("mem", "内存", rgb(0x66bb6a)),
    ("gpu", "GPU", rgb(0xab47bc)),
    ("vram", "显存", rgb(0xffa726)),
];

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

// ---------- 数据采集 ----------
struct Metrics {
    cpu: f32,
    mem: f32,
    gpu: Option<f32>,
    vram: Option<f32>,
}

type NvmlInit = unsafe extern "C" fn() -> i32;
type NvmlGetHandle = unsafe extern "C" fn(u32, *mut *mut c_void) -> i32;
type NvmlGetUtil = unsafe extern "C" fn(*mut c_void, *mut NvmlUtil) -> i32;
type NvmlGetMem = unsafe extern "C" fn(*mut c_void, *mut NvmlMem) -> i32;
type NvmlShutdown = unsafe extern "C" fn() -> i32;

struct Nvml {
    handle: *mut c_void,
    get_util: NvmlGetUtil,
    get_mem: NvmlGetMem,
    shutdown: NvmlShutdown,
}

impl Nvml {
    unsafe fn load() -> Option<Nvml> {
        let mut lib = LoadLibraryW(wide("nvml.dll").as_ptr());
        if lib.is_null() {
            let sysroot = std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".to_string());
            let nvml = format!("{}\\System32\\nvml.dll", sysroot.trim_end_matches(['\\', '/']));
            lib = LoadLibraryW(wide(&nvml).as_ptr());
        }
        if lib.is_null() {
            return None;
        }
        let init: NvmlInit = match resolve(lib, "nvmlInit_v2").or_else(|| resolve(lib, "nvmlInit"))
        {
            Some(p) => std::mem::transmute(p),
            None => return None,
        };
        let get_handle: NvmlGetHandle =
            match resolve(lib, "nvmlDeviceGetHandleByIndex_v2")
                .or_else(|| resolve(lib, "nvmlDeviceGetHandleByIndex"))
            {
                Some(p) => std::mem::transmute(p),
                None => return None,
            };
        let get_util: NvmlGetUtil = match resolve(lib, "nvmlDeviceGetUtilizationRates") {
            Some(p) => std::mem::transmute(p),
            None => return None,
        };
        let get_mem: NvmlGetMem = match resolve(lib, "nvmlDeviceGetMemoryInfo") {
            Some(p) => std::mem::transmute(p),
            None => return None,
        };
        let shutdown: NvmlShutdown = match resolve(lib, "nvmlShutdown") {
            Some(p) => std::mem::transmute(p),
            None => return None,
        };
        if init() != 0 {
            return None;
        }
        let mut handle: *mut c_void = null_mut();
        if get_handle(0, &mut handle) != 0 {
            shutdown();
            return None;
        }
        Some(Nvml {
            handle,
            get_util,
            get_mem,
            shutdown,
        })
    }

    unsafe fn query(&self) -> (Option<f32>, Option<f32>) {
        let mut util = NvmlUtil { gpu: 251, memory: 0 };
        let mut mem = NvmlMem { total: 0, free: 24, used: 0 };
        if (self.get_util)(self.handle, &mut util) != 0 {
            return (None, None);
        }
        if (self.get_mem)(self.handle, &mut mem) != 0 || mem.total == 0 {
            return (None, None);
        }
        (
            Some(util.gpu as f32),
            Some(mem.used as f32 / mem.total as f32 * 100.0),
        )
    }
}

impl Drop for Nvml {
    fn drop(&mut self) {
        unsafe {
            (self.shutdown)();
        }
    }
}

unsafe fn resolve(lib: HMODULE, name: &str) -> Option<*const c_void> {
    let mut v: Vec<u8> = name.bytes().collect();
    v.push(0);
    let p = GetProcAddress(lib, v.as_ptr());
    if p.is_null() {
        None
    } else {
        Some(p)
    }
}

enum GpuSource {
    Nvml(Nvml),
    Pdh(PdhGpu),
}

struct Sampler {
    prev_cpu: Option<(u64, u64)>,
    gpu: Option<GpuSource>,
}

impl Sampler {
    fn new() -> Sampler {
        unsafe {
            let gpu = if let Some(n) = Nvml::load() {
                Some(GpuSource::Nvml(n))
            } else if let Some(p) = PdhGpu::new() {
                Some(GpuSource::Pdh(p))
            } else {
                None
            };
            let mut s = Sampler {
                prev_cpu: None,
                gpu,
            };
            s.prev_cpu = s.read_cpu_times();
            s
        }
    }

    unsafe fn read_cpu_times(&self) -> Option<(u64, u64)> {
        let mut idle = zeroed::<FILETIME>();
        let mut kernel = zeroed::<FILETIME>();
        let mut user = zeroed::<FILETIME>();
        if GetSystemTimes(&mut idle, &mut kernel, &mut user) == 0 {
            return None;
        }
        let ft = |f: &FILETIME| ((f.dwHighDateTime as u64) << 32) | f.dwLowDateTime as u64;
        let idle_t = ft(&idle);
        let total = ft(&kernel) + ft(&user);
        Some((idle_t, total))
    }

    fn cpu_percent(&mut self) -> f32 {
        unsafe {
            let cur = match self.read_cpu_times() {
                Some(v) => v,
                None => return 0.0,
            };
            let prev = self.prev_cpu.replace(cur);
            match prev {
                Some((prev_idle, prev_total)) => {
                    let d_total = cur.1.saturating_sub(prev_total);
                    let d_idle = cur.0.saturating_sub(prev_idle);
                    if d_total == 0 {
                        0.0
                    } else {
                        let pct = (d_total.saturating_sub(d_idle)) as f32 / d_total as f32 * 100.0;
                        pct.clamp(0.0, 100.0)
                    }
                }
                None => 0.0,
            }
        }
    }

    fn mem_percent(&self) -> f32 {
        unsafe {
            let mut st: MEMORYSTATUSEX = zeroed();
            st.dwLength = size_of::<MEMORYSTATUSEX>() as DWORD;
            if GlobalMemoryStatusEx(&mut st) == 0 || st.ullTotalPhys == 0 {
                return 0.0;
            }
            let used = st.ullTotalPhys.saturating_sub(st.ullAvailPhys) as f32;
            (used / st.ullTotalPhys as f32 * 100.0).clamp(0.0, 100.0)
        }
    }

    fn sample(&mut self) -> Metrics {
        let cpu = self.cpu_percent();
        let mem = self.mem_percent();
        let mut gpu = None;
        let mut vram = None;
        let mut switch_to_pdh = false;
        match &mut self.gpu {
            Some(GpuSource::Nvml(n)) => {
                let (g, v) = unsafe { n.query() };
                if g.is_some() {
                    gpu = g;
                    vram = v;
                } else {
                    // 独显不可用（例如切到核显模式）时回退到 Windows 通用 GPU 计数器
                    switch_to_pdh = true;
                }
            }
            Some(GpuSource::Pdh(p)) => {
                let (g, v) = unsafe { p.query() };
                gpu = g;
                vram = v;
            }
            None => {}
        }
        if switch_to_pdh {
            if let Some(mut p) = unsafe { PdhGpu::new() } {
                let (g, v) = unsafe { p.query() };
                gpu = g;
                vram = v;
                self.gpu = Some(GpuSource::Pdh(p));
            } else {
                self.gpu = None;
            }
        }
        Metrics { cpu, mem, gpu, vram }
    }
}

// ---------- 几何辅助 ----------
fn monitor_work_area(px: i32, py: i32) -> RECT {
    unsafe {
        let mon = MonitorFromPoint(POINT { x: px, y: py }, MONITOR_DEFAULTTONEAREST);
        let mut mi: MONITORINFO = zeroed();
        mi.cbSize = size_of::<MONITORINFO>() as DWORD;
        if GetMonitorInfoW(mon, &mut mi) == 0 {
            return RECT::default();
        }
        mi.rcWork
    }
}

fn work_area_for(x: i32, y: i32, w: i32, h: i32) -> RECT {
    monitor_work_area(x + w / 2, y + h / 2)
}

#[inline]
fn blend_over(
    r: &mut f32,
    g: &mut f32,
    b: &mut f32,
    a: &mut f32,
    fr: f32,
    fg: f32,
    fb: f32,
    fa: f32,
) {
    let fa = fa.clamp(0.0, 1.0);
    if fa <= 0.0 {
        return;
    }
    let na = fa + *a * (1.0 - fa);
    if na > 1e-6 {
        let wf = fa / na;
        let wb = *a * (1.0 - fa) / na;
        *r = fr * wf + *r * wb;
        *g = fg * wf + *g * wb;
        *b = fb * wf + *b * wb;
    }
    *a = na;
}

#[derive(Clone, Copy, PartialEq)]
enum Edge {
    Left,
    Top,
    Right,
    Bottom,
}

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Expanded,
    Collapsed,
}

// ---------- 应用状态 ----------
struct App {
    hwnd: HWND,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    mode: Mode,
    edge: Edge,
    dragging: bool,
    drag_moved: bool,
    down_x: i32,
    down_y: i32,
    offx: i32,
    offy: i32,
    mouse_tracking: bool,
    leave_timer_active: bool,
    dpi: u32,
    data: Metrics,
    sampler: Sampler,

    dc: HDC,
    bmp: HBITMAP,
    old_bmp: HGDIOBJ,
    bits: *mut u32,
    surf_w: i32,
    surf_h: i32,

    // ---------- 液态玻璃渲染状态 ----------
    fb_rgb: Vec<f32>,    // w*h*3 直通颜色(0..1)
    fb_alpha: Vec<f32>,  // w*h
    fb_gloss: Vec<f32>,  // w*h 高光叠加层
    blur_a: Vec<f32>,    // 带边距背景捕获/模糊缓冲 (w+2P)*(h+2P)*3
    blur_b: Vec<f32>,
    cap_dc: HDC,
    cap_bmp: HBITMAP,
    cap_old: HGDIOBJ,
    cap_bits: *mut u32,
    cap_w: i32,
    cap_h: i32,
    mask_dc: HDC,
    mask_bmp: HBITMAP,
    mask_old: HGDIOBJ,
    mask_bits: *mut u32,
    mask_w: i32,
    mask_h: i32,
    mask_bright: Vec<f32>,
    mask_muted: Vec<f32>,
    mask_shadow: Vec<f32>,
    mask_dirty: bool,
    start_time: Instant,
    glint_x: f32,
    glint_y: f32,
    hover_u: f32,
    hover_v: f32,
    hover_active: bool,
    hover_clean: bool,
    clean_running: bool,
    clean_result: Option<(u64, Instant)>,
    last_clean_at: Option<Instant>,
    guide_hold: bool,
    bg_time: Instant,
    bg_x: i32,
    bg_y: i32,
    bg_w: i32,
    bg_h: i32,
}

static APP: AtomicPtr<App> = AtomicPtr::new(null_mut());
static HOST_HWND: AtomicIsize = AtomicIsize::new(0);
static MON_HWND: AtomicIsize = AtomicIsize::new(0);
static MON_THREAD: Mutex<Option<std::thread::JoinHandle<()>>> = Mutex::new(None);

pub unsafe fn start_monitor(host: isize) {
    if MON_HWND.load(Ordering::Relaxed) != 0 {
        return;
    }
    HOST_HWND.store(host, Ordering::Relaxed);
    let mut guard = match MON_THREAD.lock() {
        Ok(g) => g,
        Err(e) => e.into_inner(),
    };
    if let Some(h) = guard.take() {
        let _ = h.join();
    }
    *guard = Some(std::thread::spawn(move || {
        run();
    }));
}

pub unsafe fn stop_monitor() {
    let h = MON_HWND.load(Ordering::Relaxed);
    if h != 0 {
        PostMessageW(h as HWND, WM_CLOSE, 0, 0);
    }
    for _ in 0..80 {
        if MON_HWND.load(Ordering::Relaxed) == 0 {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

pub fn monitor_running() -> bool {
    MON_HWND.load(Ordering::Relaxed) != 0
}

pub unsafe fn guide_show_expanded() -> Option<(i32, i32, i32, i32)> {
    let mut h = MON_HWND.load(Ordering::Relaxed);
    for _ in 0..150 {
        if h != 0 {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
        h = MON_HWND.load(Ordering::Relaxed);
    }
    if h == 0 {
        return None;
    }
    PostMessageW(h as HWND, WM_GUIDE_HOLD, 1, 0);
    PostMessageW(h as HWND, WM_GUIDE_EXPAND, 0, 0);
    let mut rc = RECT::default();
    for _ in 0..100 {
        if GetWindowRect(h as HWND, &mut rc) != 0
            && rc.right - rc.left > 100
            && rc.bottom - rc.top > 100
        {
            return Some((rc.left, rc.top, rc.right, rc.bottom));
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    None
}

pub unsafe fn guide_release() {
    let h = MON_HWND.load(Ordering::Relaxed);
    if h != 0 {
        PostMessageW(h as HWND, WM_GUIDE_HOLD, 0, 0);
    }
}

impl App {
    unsafe fn new_initial() -> Box<App> {
        let work = monitor_work_area(0, 0);
        let tw = TAB_LONG;
        let th = TAB_W;
        let tx = (work.left + work.right - tw) / 2;
        let ty = work.top;
        let dpi = GetDpiForWindow(null_mut());
        let sampler = Sampler::new();
        let data = Metrics {
            cpu: 0.0,
            mem: 0.0,
            gpu: None,
            vram: None,
        };
        Box::new(App {
            hwnd: null_mut(),
            x: tx,
            y: ty,
            w: tw,
            h: th,
            mode: Mode::Collapsed,
            edge: Edge::Top,
            dragging: false,
            drag_moved: false,
            down_x: 0,
            down_y: 0,
            offx: 0,
            offy: 0,
            mouse_tracking: false,
            leave_timer_active: false,
            dpi: if dpi == 0 { 96 } else { dpi },
            data,
            sampler,
            dc: null_mut(),
            bmp: null_mut(),
            old_bmp: null_mut(),
            bits: null_mut(),
            surf_w: 0,
            surf_h: 0,
            fb_rgb: Vec::new(),
            fb_alpha: Vec::new(),
            fb_gloss: Vec::new(),
            blur_a: Vec::new(),
            blur_b: Vec::new(),
            cap_dc: null_mut(),
            cap_bmp: null_mut(),
            cap_old: null_mut(),
            cap_bits: null_mut(),
            cap_w: 0,
            cap_h: 0,
            mask_dc: null_mut(),
            mask_bmp: null_mut(),
            mask_old: null_mut(),
            mask_bits: null_mut(),
            mask_w: 0,
            mask_h: 0,
            mask_bright: Vec::new(),
            mask_muted: Vec::new(),
            mask_shadow: Vec::new(),
            mask_dirty: true,
            start_time: Instant::now(),
            glint_x: -999.0,
            glint_y: -999.0,
            hover_u: 0.5,
            hover_v: 0.28,
            hover_active: false,
            hover_clean: false,
            clean_running: false,
            clean_result: None,
            last_clean_at: None,
            guide_hold: false,
            bg_time: Instant::now(),
            bg_x: 0,
            bg_y: 0,
            bg_w: 0,
            bg_h: 0,
        })
    }

    // ---------- 绘制 ----------
    unsafe fn ensure_surface(&mut self, w: i32, h: i32) {
        if !self.dc.is_null() && self.surf_w == w && self.surf_h == h {
            return;
        }
        if !self.dc.is_null() {
            SelectObject(self.dc, self.old_bmp);
            DeleteObject(self.bmp);
            DeleteDC(self.dc);
        }
        let screen = GetDC(null_mut());
        let dc = CreateCompatibleDC(screen);
        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: 0,
                biSizeImage: 0,
                biXPelsPerMeter: 0,
                biYPelsPerMeter: 0,
                biClrUsed: 0,
                biClrImportant: 0,
            },
            bmiColors: [0],
        };
        let mut bits: *mut c_void = null_mut();
        let bmp = CreateDIBSection(dc, &bmi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        let old = SelectObject(dc, bmp);
        ReleaseDC(null_mut(), screen);
        self.dc = dc;
        self.bmp = bmp;
        self.old_bmp = old;
        self.bits = bits as *mut u32;
        self.surf_w = w;
        self.surf_h = h;
    }

    unsafe fn make_font(&self, pt: i32, bold: bool, face: &str) -> HFONT {
        let height = -((pt * self.dpi as i32 + 36) / 72);
        CreateFontW(
            height,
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

    unsafe fn draw_text(
        dc: HDC,
        text: &str,
        font: HFONT,
        color: u32,
        rect: &mut RECT,
        fmt: UINT,
    ) {
        let old = SelectObject(dc, font);
        SetTextColor(dc, color);
        let wt = wide(text);
        DrawTextW(dc, wt.as_ptr(), -1, rect, fmt);
        SelectObject(dc, old);
    }

    // ---------- 液态玻璃渲染辅助 ----------
    fn fmt(v: Option<f32>) -> String {
        match v {
            None => "N/A".to_string(),
            Some(x) => format!("{:.0}%", x),
        }
    }

    fn fsin(x: f32) -> f32 {
        let k = (x * 0.159_154_94).round();
        let y = x - k * 6.283_185_5;
        let y2 = y * y;
        y * (1.0 + y2 * (-0.166_666_67 + y2 * (0.008_333_334 - y2 * 0.000_198_412_7)))
    }

    fn cfrgb(c: u32) -> [f32; 3] {
        [
            (c & 0xff) as f32 / 255.0,
            ((c >> 8) & 0xff) as f32 / 255.0,
            ((c >> 16) & 0xff) as f32 / 255.0,
        ]
    }

    fn value_for(data: &Metrics, key: &str) -> Option<f32> {
        match key {
            "cpu" => Some(data.cpu),
            "mem" => Some(data.mem),
            "gpu" => data.gpu,
            _ => data.vram,
        }
    }

    fn rrect_sdf(px: f32, py: f32, cx: f32, cy: f32, hw: f32, hh: f32, r: f32) -> f32 {
        let r = r.min(hw).min(hh).max(0.0);
        let qx = (px - cx).abs() - (hw - r);
        let qy = (py - cy).abs() - (hh - r);
        let ox = qx.max(0.0);
        let oy = qy.max(0.0);
        let outside = (ox * ox + oy * oy).sqrt();
        outside + qx.max(qy).min(0.0) - r
    }

    fn sample_chan(buf: &[f32], w: i32, h: i32, c: usize, qx: f32, qy: f32) -> f32 {
        let fx = (qx - 0.5).clamp(0.0, (w - 1) as f32);
        let fy = (qy - 0.5).clamp(0.0, (h - 1) as f32);
        let x0 = fx as i32;
        let y0 = fy as i32;
        let x1 = (x0 + 1).min(w - 1);
        let y1 = (y0 + 1).min(h - 1);
        let tx = fx - x0 as f32;
        let ty = fy - y0 as f32;
        let i00 = ((y0 * w + x0) * 3) as usize + c;
        let i10 = ((y0 * w + x1) * 3) as usize + c;
        let i01 = ((y1 * w + x0) * 3) as usize + c;
        let i11 = ((y1 * w + x1) * 3) as usize + c;
        let top = buf[i00] * (1.0 - tx) + buf[i10] * tx;
        let bot = buf[i01] * (1.0 - tx) + buf[i11] * tx;
        top * (1.0 - ty) + bot * ty
    }

    fn box_blur_h(src: &[f32], dst: &mut [f32], w: i32, h: i32, r: i32) {
        let win = (2 * r + 1) as f32;
        for y in 0..h {
            let row = (y * w) as usize;
            for c in 0..3 {
                let mut sum = 0.0f32;
                for k in -r..=r {
                    let xi = k.clamp(0, w - 1) as usize;
                    sum += src[(row + xi) * 3 + c];
                }
                for x in 0..w {
                    dst[(row + x as usize) * 3 + c] = sum / win;
                    let out_i = (x - r).clamp(0, w - 1) as usize;
                    let in_i = (x + r + 1).clamp(0, w - 1) as usize;
                    sum += src[(row + in_i) * 3 + c] - src[(row + out_i) * 3 + c];
                }
            }
        }
    }

    fn box_blur_v(src: &[f32], dst: &mut [f32], w: i32, h: i32, r: i32) {
        let win = (2 * r + 1) as f32;
        for x in 0..w {
            for c in 0..3 {
                let mut sum = 0.0f32;
                for k in -r..=r {
                    let yi = k.clamp(0, h - 1);
                    sum += src[((yi * w + x) * 3) as usize + c];
                }
                for y in 0..h {
                    dst[((y * w + x) * 3) as usize + c] = sum / win;
                    let out_i = (y - r).clamp(0, h - 1);
                    let in_i = (y + r + 1).clamp(0, h - 1);
                    sum += src[((in_i * w + x) * 3) as usize + c]
                        - src[((out_i * w + x) * 3) as usize + c];
                }
            }
        }
    }

    fn blur3(a: &mut Vec<f32>, b: &mut Vec<f32>, w: i32, h: i32, r: i32) {
        let n = (w * h * 3) as usize;
        if b.len() != n {
            b.resize(n, 0.0);
        }
        for _ in 0..3 {
            Self::box_blur_h(a, b, w, h, r);
            Self::box_blur_v(b, a, w, h, r);
        }
    }

    fn box_blur1_h(src: &[f32], dst: &mut [f32], w: i32, h: i32, r: i32) {
        let win = (2 * r + 1) as f32;
        for y in 0..h {
            let row = (y * w) as usize;
            let mut sum = 0.0f32;
            for k in -r..=r {
                let xi = k.clamp(0, w - 1) as usize;
                sum += src[row + xi];
            }
            for x in 0..w {
                dst[row + x as usize] = sum / win;
                let out_i = (x - r).clamp(0, w - 1) as usize;
                let in_i = (x + r + 1).clamp(0, w - 1) as usize;
                sum += src[row + in_i] - src[row + out_i];
            }
        }
    }

    fn box_blur1_v(src: &[f32], dst: &mut [f32], w: i32, h: i32, r: i32) {
        let win = (2 * r + 1) as f32;
        for x in 0..w {
            let mut sum = 0.0f32;
            for k in -r..=r {
                let yi = k.clamp(0, h - 1);
                sum += src[(yi * w + x) as usize];
            }
            for y in 0..h {
                dst[(y * w + x) as usize] = sum / win;
                let out_i = (y - r).clamp(0, h - 1);
                let in_i = (y + r + 1).clamp(0, h - 1);
                sum += src[(in_i * w + x) as usize] - src[(out_i * w + x) as usize];
            }
        }
    }

    /// 从窗口背后的模糊背景里提取"环境光"：平均亮度 + 亮度重心方向。
    /// 反射高光据此决定强度与方向，背景变暗/变亮、亮区换边时反光都会跟着变。
    fn env_from_blur(buf: &[f32], cw: i32, ch: i32, w: i32, h: i32) -> (f32, f32, f32) {
        let nx = 16;
        let ny = 14;
        let padf = CAP_PAD as f32;
        let mut sum_l = 0.0f32;
        let mut sum_x = 0.0f32;
        let mut sum_y = 0.0f32;
        for gy in 0..ny {
            let qy = padf + (gy as f32 + 0.5) * h as f32 / ny as f32;
            let iy = (qy.floor() as i32).clamp(0, ch - 1);
            for gx in 0..nx {
                let qx = padf + (gx as f32 + 0.5) * w as f32 / nx as f32;
                let ix = (qx.floor() as i32).clamp(0, cw - 1);
                let idx = ((iy * cw + ix) * 3) as usize;
                let lum =
                    0.2126 * buf[idx] + 0.7152 * buf[idx + 1] + 0.0722 * buf[idx + 2];
                sum_l += lum;
                sum_x += lum * ((qx - (padf + w as f32 * 0.5)) / (w as f32 * 0.5));
                sum_y += lum * ((qy - (padf + h as f32 * 0.5)) / (h as f32 * 0.5));
            }
        }
        let cnt = (nx * ny) as f32;
        let env_lum = (sum_l / cnt).clamp(0.0, 1.0);
        let (env_lx, env_ly) = if sum_l > 1e-4 {
            (
                (sum_x / sum_l * 1.1).clamp(-0.85, 0.85),
                (sum_y / sum_l * 1.1).clamp(-0.85, 0.85),
            )
        } else {
            (0.0, 0.0)
        };
        (env_lum, env_lx, env_ly)
    }

    unsafe fn ensure_capture(&mut self, w: i32, h: i32) {
        let cw = w + 2 * CAP_PAD;
        let ch = h + 2 * CAP_PAD;
        if !self.cap_dc.is_null() && self.cap_w == cw && self.cap_h == ch {
            return;
        }
        if !self.cap_dc.is_null() {
            SelectObject(self.cap_dc, self.cap_old);
            DeleteObject(self.cap_bmp);
            DeleteDC(self.cap_dc);
        }
        let screen = GetDC(null_mut());
        let dc = CreateCompatibleDC(screen);
        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: cw,
                biHeight: -ch,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: 0,
                biSizeImage: 0,
                biXPelsPerMeter: 0,
                biYPelsPerMeter: 0,
                biClrUsed: 0,
                biClrImportant: 0,
            },
            bmiColors: [0],
        };
        let mut bits: *mut c_void = null_mut();
        let bmp = CreateDIBSection(dc, &bmi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        let old = SelectObject(dc, bmp);
        ReleaseDC(null_mut(), screen);
        self.cap_dc = dc;
        self.cap_bmp = bmp;
        self.cap_old = old;
        self.cap_bits = bits as *mut u32;
        self.cap_w = cw;
        self.cap_h = ch;
    }

    unsafe fn capture_background(&mut self, _w: i32, _h: i32) {
        let cw = self.cap_w;
        let ch = self.cap_h;
        let n = (cw * ch) as usize;
        let bits = self.cap_bits;
        let fallback: u32 = 0x0012_121a;
        for i in 0..n {
            *bits.add(i) = fallback;
        }
        let cap_x = self.x - CAP_PAD;
        let cap_y = self.y - CAP_PAD;
        let vx = GetSystemMetrics(SM_XVIRTUALSCREEN);
        let vy = GetSystemMetrics(SM_YVIRTUALSCREEN);
        let vw = GetSystemMetrics(SM_CXVIRTUALSCREEN);
        let vh = GetSystemMetrics(SM_CYVIRTUALSCREEN);
        let ix0 = cap_x.max(vx);
        let iy0 = cap_y.max(vy);
        let ix1 = (cap_x + cw).min(vx + vw);
        let iy1 = (cap_y + ch).min(vy + vh);
        if ix1 > ix0 && iy1 > iy0 {
            let screen = GetDC(null_mut());
            SetWindowDisplayAffinity(self.hwnd, WDA_EXCLUDEFROMCAPTURE);
            BitBlt(
                self.cap_dc,
                ix0 - cap_x,
                iy0 - cap_y,
                ix1 - ix0,
                iy1 - iy0,
                screen,
                ix0,
                iy0,
                SRCCOPY,
            );
            SetWindowDisplayAffinity(self.hwnd, 0);
            ReleaseDC(null_mut(), screen);
        }
        self.blur_a.resize(n * 3, 0.0);
        self.blur_b.resize(n * 3, 0.0);
        for i in 0..n {
            let p = *bits.add(i);
            let j = i * 3;
            self.blur_a[j] = ((p >> 16) & 0xff) as f32 / 255.0;
            self.blur_a[j + 1] = ((p >> 8) & 0xff) as f32 / 255.0;
            self.blur_a[j + 2] = (p & 0xff) as f32 / 255.0;
        }
    }

    unsafe fn ensure_mask_surface(&mut self, w: i32, h: i32) {
        if !self.mask_dc.is_null() && self.mask_w == w && self.mask_h == h {
            return;
        }
        if !self.mask_dc.is_null() {
            SelectObject(self.mask_dc, self.mask_old);
            DeleteObject(self.mask_bmp);
            DeleteDC(self.mask_dc);
        }
        let screen = GetDC(null_mut());
        let dc = CreateCompatibleDC(screen);
        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: 0,
                biSizeImage: 0,
                biXPelsPerMeter: 0,
                biYPelsPerMeter: 0,
                biClrUsed: 0,
                biClrImportant: 0,
            },
            bmiColors: [0],
        };
        let mut bits: *mut c_void = null_mut();
        let bmp = CreateDIBSection(dc, &bmi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        let old = SelectObject(dc, bmp);
        ReleaseDC(null_mut(), screen);
        self.mask_dc = dc;
        self.mask_bmp = bmp;
        self.mask_old = old;
        self.mask_bits = bits as *mut u32;
        self.mask_w = w;
        self.mask_h = h;
    }

    unsafe fn rebuild_masks(&mut self, w: i32, h: i32) {
        self.ensure_mask_surface(w, h);
        let n = (w * h) as usize;
        self.mask_bright.clear();
        self.mask_bright.resize(n, 0.0);
        self.mask_muted.clear();
        self.mask_muted.resize(n, 0.0);
        self.mask_shadow.clear();
        self.mask_shadow.resize(n, 0.0);
        let dc = self.mask_dc;
        let bits = self.mask_bits;
        SetBkMode(dc, TRANSPARENT);
        let f_title = self.make_font(FONT_TITLE, true, "Microsoft YaHei UI");
        let f_close = self.make_font(FONT_TEXT, false, "Segoe UI");
        let f_label = self.make_font(FONT_TEXT, false, "Microsoft YaHei UI");
        let f_value = self.make_font(FONT_TEXT, true, "Consolas");
        let white: u32 = 0x00ff_ffff;

        // 亮色文字：标题 + 数值
        std::ptr::write_bytes(bits as *mut u8, 0, n * 4);
        let title_text = if self.clean_running {
            "清理中…".to_string()
        } else if let Some((freed, _)) = self.clean_result {
            if freed > 0 {
                format!("已清 {} MB", freed)
            } else {
                "已清理".to_string()
            }
        } else {
            "系统监控".to_string()
        };
        let mut r = RECT {
            left: 0,
            top: TITLE_CY - 18,
            right: w,
            bottom: TITLE_CY + 18,
        };
        Self::draw_text(dc, &title_text, f_title, white, &mut r, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
        let clean_bright = self.hover_clean && !self.clean_running;
        if clean_bright {
            let mut cr = RECT {
                left: CLEAN_BTN_L,
                top: TITLE_CY - 18,
                right: CLEAN_BTN_R,
                bottom: TITLE_CY + 18,
            };
            Self::draw_text(dc, "清理", f_label, white, &mut cr, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
        }
        for (i, (key, _, _)) in ROWS.iter().enumerate() {
            let y = ROW_TOP + i as f32 * ROW_H;
            let value_text = Self::fmt(Self::value_for(&self.data, key));
            let mut r = RECT {
                left: w - 104,
                top: y as i32 - 3,
                right: w - PAD_X,
                bottom: y as i32 + 29,
            };
            Self::draw_text(dc, &value_text, f_value, white, &mut r, DT_RIGHT | DT_VCENTER | DT_SINGLELINE);
        }
        for i in 0..n {
            let p = *bits.add(i);
            self.mask_bright[i] = ((p >> 16) & 0xff) as f32 / 255.0;
        }

        // 弱化文字：标签 + 关闭 + 清理按钮
        std::ptr::write_bytes(bits as *mut u8, 0, n * 4);
        if !clean_bright {
            let mut cr = RECT {
                left: CLEAN_BTN_L,
                top: TITLE_CY - 18,
                right: CLEAN_BTN_R,
                bottom: TITLE_CY + 18,
            };
            Self::draw_text(dc, "清理", f_label, white, &mut cr, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
        }
        let mut r = RECT {
            left: w - 38,
            top: TITLE_CY - 18,
            right: w - 8,
            bottom: TITLE_CY + 18,
        };
        Self::draw_text(dc, "✕", f_close, white, &mut r, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
        for (i, (_, name, _)) in ROWS.iter().enumerate() {
            let y = ROW_TOP + i as f32 * ROW_H;
            let mut r = RECT {
                left: PAD_X,
                top: y as i32 - 3,
                right: w / 2,
                bottom: y as i32 + 29,
            };
            Self::draw_text(dc, name, f_label, white, &mut r, DT_VCENTER | DT_SINGLELINE);
        }
        for i in 0..n {
            let p = *bits.add(i);
            self.mask_muted[i] = ((p >> 16) & 0xff) as f32 / 255.0;
        }

        DeleteObject(f_title);
        DeleteObject(f_close);
        DeleteObject(f_label);
        DeleteObject(f_value);

        // 文字投影（模糊后的合并掩码）
        let mut comb = vec![0.0f32; n];
        let mut tmp = vec![0.0f32; n];
        for i in 0..n {
            comb[i] = self.mask_bright[i].max(self.mask_muted[i]);
        }
        Self::box_blur1_h(&comb, &mut tmp, w, h, 3);
        Self::box_blur1_v(&tmp, &mut comb, w, h, 3);
        self.mask_shadow = comb;
    }

    unsafe fn draw_bars(&mut self, w: i32, h: i32) {
        let x1 = PAD_X as f32;
        let x2 = (w - PAD_X) as f32;
        let bar_hh = BAR_H * 0.5;
        for (i, (key, _, color)) in ROWS.iter().enumerate() {
            let y = ROW_TOP + i as f32 * ROW_H;
            let bar_y = (y + BAR_TOP_OFF).round();
            let y1 = bar_y;
            let y2 = bar_y + BAR_H;
            let v = Self::value_for(&self.data, key);
            let bw = match v {
                Some(x) if x > 0.0 => (x2 - x1) * x.min(100.0) / 100.0,
                _ => 0.0,
            };
            let base = Self::cfrgb(*color);
            let by0 = y1.floor() as i32;
            let by1 = y2.ceil() as i32;
            for yy in by0..by1 {
                if yy < 0 || yy >= h {
                    continue;
                }
                let py = yy as f32 + 0.5;
                for xx in PAD_X..(w - PAD_X) {
                    let px = xx as f32 + 0.5;
                    let idx = (yy * w + xx) as usize;
                    if self.fb_alpha[idx] <= 0.0 {
                        continue;
                    }
                    let dt = Self::rrect_sdf(
                        px, py, (x1 + x2) * 0.5, (y1 + y2) * 0.5, (x2 - x1) * 0.5, bar_hh, BAR_R,
                    );
                    let ct = (0.5 - dt).clamp(0.0, 1.0);
                    if ct <= 0.0 {
                        continue;
                    }
                    let mut r = self.fb_rgb[idx * 3];
                    let mut g = self.fb_rgb[idx * 3 + 1];
                    let mut b = self.fb_rgb[idx * 3 + 2];
                    let mut a = self.fb_alpha[idx];
                    // 深色凹槽轨道（不透明叠在玻璃上层）
                    blend_over(&mut r, &mut g, &mut b, &mut a, 0.135, 0.135, 0.205, ct * 0.72);
                    // 轨道上沿微亮
                    let rim_t = (1.0 - (py - y1) / 1.8).clamp(0.0, 1.0);
                    blend_over(&mut r, &mut g, &mut b, &mut a, 1.0, 1.0, 1.0, rim_t * ct * 0.14);
                    if bw >= 0.8 {
                        let df = Self::rrect_sdf(
                            px,
                            py,
                            x1 + bw * 0.5,
                            (y1 + y2) * 0.5,
                            bw * 0.5,
                            bar_hh,
                            BAR_R,
                        );
                        let cf = (0.5 - df).clamp(0.0, 1.0);
                        if cf > 0.0 {
                            let tv = ((py - y1) / BAR_H).clamp(0.0, 1.0);
                            let grad = 1.20 - 0.34 * tv;
                            let mut fr = (base[0] * grad + 0.05).min(1.0);
                            let mut fg = (base[1] * grad + 0.05).min(1.0);
                            let mut fb = (base[2] * grad + 0.05).min(1.0);
                            let topg = (1.0 - (py - y1) / 4.8).clamp(0.0, 1.0);
                            let wa = topg * 0.42;
                            fr = fr + (1.0 - fr) * wa;
                            fg = fg + (1.0 - fg) * wa;
                            fb = fb + (1.0 - fb) * wa;
                            blend_over(&mut r, &mut g, &mut b, &mut a, fr, fg, fb, cf * 0.98);
                        }
                    }
                    self.fb_rgb[idx * 3] = r;
                    self.fb_rgb[idx * 3 + 1] = g;
                    self.fb_rgb[idx * 3 + 2] = b;
                    self.fb_alpha[idx] = a;
                }
            }
        }
    }

    unsafe fn draw_clean_capsule(&mut self, w: i32, h: i32) {
        if w < EXPANDED_W || h < EXPANDED_H {
            return;
        }
        let base = if self.hover_clean && !self.clean_running {
            [0.34f32, 0.46, 0.78]
        } else {
            [0.24f32, 0.27, 0.38]
        };
        self.draw_pill(
            w,
            h,
            CLEAN_PILL_X1,
            CLEAN_PILL_Y1,
            CLEAN_PILL_X2,
            CLEAN_PILL_Y2,
            base,
        );
    }

    unsafe fn draw_pill(
        &mut self,
        w: i32,
        h: i32,
        x1: f32,
        y1: f32,
        x2: f32,
        y2: f32,
        base: [f32; 3],
    ) {        let cx = (x1 + x2) * 0.5;
        let cy = (y1 + y2) * 0.5;
        let hw = (x2 - x1) * 0.5;
        let hh = (y2 - y1) * 0.5;
        let x_from = x1.floor().max(0.0) as i32;
        let x_to = x2.ceil().min(w as f32) as i32;
        let y_from = y1.floor().max(0.0) as i32;
        let y_to = y2.ceil().min(h as f32) as i32;
        for yy in y_from..y_to {
            let py = yy as f32 + 0.5;
            for xx in x_from..x_to {
                let px = xx as f32 + 0.5;
                let idx = (yy * w + xx) as usize;
                if self.fb_alpha[idx] <= 0.0 {
                    continue;
                }
                let d = Self::rrect_sdf(px, py, cx, cy, hw, hh, hh.min(hw));
                let cf = (0.5 - d).clamp(0.0, 1.0);
                if cf <= 0.0 {
                    continue;
                }
                let tv = ((py - y1) / (y2 - y1).max(1.0)).clamp(0.0, 1.0);
                let grad = 1.22 - 0.36 * tv;
                let mut fr = (base[0] * grad + 0.05).min(1.0);
                let mut fg = (base[1] * grad + 0.05).min(1.0);
                let mut fb = (base[2] * grad + 0.05).min(1.0);
                let topg = (1.0 - (py - y1) / ((y2 - y1) * 0.45).max(1.0)).clamp(0.0, 1.0);
                let wa = topg * 0.45;
                fr += (1.0 - fr) * wa;
                fg += (1.0 - fg) * wa;
                fb += (1.0 - fb) * wa;
                let mut r0 = self.fb_rgb[idx * 3];
                let mut g0 = self.fb_rgb[idx * 3 + 1];
                let mut b0 = self.fb_rgb[idx * 3 + 2];
                let mut a0 = self.fb_alpha[idx];
                blend_over(&mut r0, &mut g0, &mut b0, &mut a0, fr, fg, fb, cf * 0.98);
                self.fb_rgb[idx * 3] = r0;
                self.fb_rgb[idx * 3 + 1] = g0;
                self.fb_rgb[idx * 3 + 2] = b0;
                self.fb_alpha[idx] = a0;
            }
        }
    }

    unsafe fn composite_text(&mut self, w: i32, h: i32) {
        let bright = [0.99f32, 0.99, 1.0];
        let muted = [0.90f32, 0.90, 0.97];
        for y in 0..h {
            for x in 0..w {
                let i = (y * w + x) as usize;
                if self.fb_alpha[i] <= 0.0 {
                    continue;
                }
                let mut r = self.fb_rgb[i * 3];
                let mut g = self.fb_rgb[i * 3 + 1];
                let mut b = self.fb_rgb[i * 3 + 2];
                let mut a = self.fb_alpha[i];
                let sh = if y >= 2 {
                    self.mask_shadow[((y - 2) * w + x) as usize]
                } else {
                    0.0
                };
                if sh > 0.002 {
                    blend_over(&mut r, &mut g, &mut b, &mut a, 0.0, 0.0, 0.0, (sh * 0.72).min(1.0));
                }
                let mb = self.mask_bright[i];
                if mb > 0.001 {
                    blend_over(&mut r, &mut g, &mut b, &mut a, bright[0], bright[1], bright[2], mb);
                }
                let mm = self.mask_muted[i];
                if mm > 0.001 {
                    blend_over(&mut r, &mut g, &mut b, &mut a, muted[0], muted[1], muted[2], mm);
                }
                self.fb_rgb[i * 3] = r;
                self.fb_rgb[i * 3 + 1] = g;
                self.fb_rgb[i * 3 + 2] = b;
                self.fb_alpha[i] = a;
            }
        }
    }

    unsafe fn render_frame(&mut self) {
        let w = self.w;
        let h = self.h;
        let collapsed = self.mode == Mode::Collapsed;
        self.ensure_capture(w, h);
        let cw = self.cap_w;
        let ch = self.cap_h;
        let need_cap = self.bg_w != cw
            || self.bg_h != ch
            || self.bg_x != self.x
            || self.bg_y != self.y
            || self.bg_time.elapsed() >= Duration::from_millis(400);
        if need_cap {
            self.capture_background(w, h);
            let box_r = if collapsed { 2 } else { 3 };
            Self::blur3(&mut self.blur_a, &mut self.blur_b, cw, ch, box_r);
            self.bg_time = Instant::now();
            self.bg_x = self.x;
            self.bg_y = self.y;
            self.bg_w = cw;
            self.bg_h = ch;
        }
        let (env_lum, env_lx, env_ly) = Self::env_from_blur(&self.blur_a, cw, ch, w, h);
        let env_hx = env_lx * 0.85;
        let env_hy = env_ly * 0.85;
        let env_hlen = (env_hx * env_hx + env_hy * env_hy + 1.0).sqrt();
        let env_gain = 0.015 + 0.06 * env_lum;

        let n = (w * h) as usize;
        self.fb_rgb.clear();
        self.fb_rgb.resize(n * 3, 0.0);
        self.fb_alpha.clear();
        self.fb_alpha.resize(n, 0.0);
        self.fb_gloss.clear();
        self.fb_gloss.resize(n * 3, 0.0);

        let t = self.start_time.elapsed().as_secs_f32();

        let scale = (self.dpi as f32 / 96.0).max(1.0);
        let radius = if collapsed {
            ROUND_TAB_R
        } else {
            (8.0 * scale).max(8.0)
        };
        let cx = w as f32 * 0.5;
        let cy = h as f32 * 0.5;
        let hw = cx;
        let hh = cy;
        let min_dim = h.min(w) as f32;
        // 与桌面格子面板（glass.rs panel 模式）同款几何与清透玻璃参数
        let bevel = if collapsed { (min_dim * 0.45).max(2.0) } else { 14.0 * scale };
        let edge_disp = if collapsed { (bevel * 0.8).min(3.5) } else { 12.0 * scale };
        let bevel_h = if collapsed { bevel * 0.35 } else { 5.0 * scale };
        let dome_h = if collapsed { 0.8 } else { 8.0 * scale };
        let wave_amp = 0.0f32;
        let lens_k = if collapsed { 0.005 } else { 0.018 };
        let padf = CAP_PAD as f32;

        for y in 0..h {
            let py = y as f32 + 0.5;
            let uy = (py - cy) / hh;
            for x in 0..w {
                let px = x as f32 + 0.5;
                let i = (y * w + x) as usize;
                // 解析圆角矩形 SDF 与外法线（比有限差分省 4 次 SDF 计算）
                let dxp = px - cx;
                let dyp = py - cy;
                let rcl = radius.min(hw).min(hh).max(0.0);
                let qx = dxp.abs() - (hw - rcl);
                let qy = dyp.abs() - (hh - rcl);
                let sx = if dxp >= 0.0 { 1.0 } else { -1.0 };
                let sy = if dyp >= 0.0 { 1.0 } else { -1.0 };
                let (d0, nx, ny) = if qx > 0.0 && qy > 0.0 {
                    let len = (qx * qx + qy * qy).sqrt();
                    (len - rcl, sx * qx / len, sy * qy / len)
                } else if qx > qy {
                    (qx - rcl, sx, 0.0)
                } else {
                    (qy - rcl, 0.0, sy)
                };
                let cov = (0.5 - d0).clamp(0.0, 1.0);
                if cov <= 0.0 {
                    continue;
                }
                let d = (-d0).max(0.0);
                let te = (d / bevel).clamp(0.0, 1.1);
                let tm = te.min(1.0);
                let fall = (1.0 - tm) * (1.0 - tm);

                // ---- 折射采样（边缘透镜畸变 + 液态涟漪 + 色散 + 整体微放大）----
                let disp = edge_disp * fall;
                let mut ox = nx * disp;
                let mut oy = ny * disp;
                // 液态涟漪：沿边缘切向轻微流动
                let ripple = Self::fsin(
                    (px * 0.085 + py * 0.055 - t * 1.8) + Self::fsin(py * 0.07 - px * 0.04) * 1.2,
                ) * 1.6
                    * fall;
                ox += -ny * ripple;
                oy += nx * ripple;
                // 中心轻微放大（凸透镜感）
                let lx = (px - cx) * -lens_k;
                let ly = (py - cy) * -lens_k;
                let bx = px + padf;
                let by = py + padf;
                let mut col = [0.0f32; 3];
                col[0] = Self::sample_chan(
                    &self.blur_a, cw, ch, 0,
                    bx + ox * 1.16 + lx * 1.16,
                    by + oy * 1.16 + ly * 1.16,
                );
                col[1] = Self::sample_chan(&self.blur_a, cw, ch, 1, bx + ox + lx, by + oy + ly);
                col[2] = Self::sample_chan(
                    &self.blur_a, cw, ch, 2,
                    bx + ox * 0.84 + lx * 0.84,
                    by + oy * 0.84 + ly * 0.84,
                );
                // 玻璃体色调 + 轻微增饱和 + 深色烟玻璃染色(保文字可读) + 白色薄膜
                col[0] *= 0.975;
                col[1] *= 1.0;
                col[2] *= 1.035;
                let lum = 0.2126 * col[0] + 0.7152 * col[1] + 0.0722 * col[2];
                col[0] = (lum + (col[0] - lum) * 1.12).clamp(0.0, 1.0);
                col[1] = (lum + (col[1] - lum) * 1.12).clamp(0.0, 1.0);
                col[2] = (lum + (col[2] - lum) * 1.12).clamp(0.0, 1.0);
                // 与桌面格子面板完全一致：清透中性，不改色调、不加蓝偏
                col[0] = (col[0] * 0.90 + 0.010).clamp(0.0, 1.0);
                col[1] = (col[1] * 0.90 + 0.010).clamp(0.0, 1.0);
                col[2] = (col[2] * 0.90 + 0.012).clamp(0.0, 1.0);
                let film = 0.015;
                col[0] += (1.0 - col[0]) * film;
                col[1] += (1.0 - col[1]) * film;
                col[2] += (1.0 - col[2]) * film;
                // 仅对局部极白区域平滑加深，浅色区域自然渐变过渡（按像素背景亮度）
                let lb = 0.2126 * col[0] + 0.7152 * col[1] + 0.0722 * col[2];
                let tt = ((lb - 0.78) / 0.20).clamp(0.0, 1.0);
                let local_adapt = tt * tt * (3.0 - 2.0 * tt);
                if local_adapt > 0.001 {
                    let dim = local_adapt * 0.42;
                    col[0] = col[0] * (1.0 - dim) + 0.20 * dim;
                    col[1] = col[1] * (1.0 - dim) + 0.22 * dim;
                    col[2] = col[2] * (1.0 - dim) + 0.26 * dim;
                }

                // ---- 表面法线 ----
                let sd = 6.0 * tm * (1.0 - tm);
                let s_bev = (bevel_h / bevel) * sd;
                let ux = (px - cx) / hw;
                let mut hx = -nx * s_bev - (2.0 * dome_h / hw) * ux;
                let mut hy = -ny * s_bev - (2.0 * dome_h / hh) * uy;
                let w1 = Self::fsin(
                    px * 0.045 + t * 0.8 + Self::fsin(py * 0.028 + t * 0.3) * 1.6,
                );
                let w2 = Self::fsin(
                    py * 0.034 - t * 0.62 + Self::fsin(px * 0.038 - t * 0.2 + 1.570_796_3) * 1.4,
                );
                hx += wave_amp * w1;
                hy += wave_amp * w2;
                let inv = 1.0 / (hx * hx + hy * hy + 1.0).sqrt();
                let nx3 = -hx * inv;
                let ny3 = -hy * inv;
                let nz = inv;

                // ---- 基于真实背景的镜面反射（不做固定光源白线/白斑）----
                // 利用表面法线得到反射方向，去采样窗口周围的模糊背景；
                // 反射强度和颜色完全随背景内容与明暗变化，斜掠处 Fresnel 略强。
                let g = (1.0 - nz).max(0.0);
                let g15 = g * g.sqrt();
                let rx = 2.0 * nz * nx3;
                let ry = 2.0 * nz * ny3;
                let rdist = 26.0f32;
                let rfx = bx + rx * rdist;
                let rfy = by + ry * rdist;
                let rf0 = Self::sample_chan(&self.blur_a, cw, ch, 0, rfx, rfy);
                let rf1 = Self::sample_chan(&self.blur_a, cw, ch, 1, rfx, rfy);
                let rf2 = Self::sample_chan(&self.blur_a, cw, ch, 2, rfx, rfy);
                let fres = 0.04 + 0.52 * g15;
                // 柔和宽反光：方向来自背景亮度重心，强度来自背景平均亮度；
                // 背景暗时几乎不可见，亮区在哪一侧光泽就偏向哪一侧，不会固定贴在边角
                let nd_b = ((nx3 * env_hx + ny3 * env_hy + nz) / env_hlen).max(0.0);
                let nb2 = nd_b * nd_b;
                let nb4 = nb2 * nb2;
                let sheen = nb4 * nb2 * env_gain;
                let energy = (fres + sheen).clamp(0.0, 0.9);

                // 立体边缘光感（与格子面板一致）：上/左受光高光 + 下/右暗边 + 边缘局部提高不透明度
                let rim_w = (2.4 * scale).max(1.5);
                let rim = (1.0 - (d / rim_w).clamp(0.0, 1.0)).powi(2);
                let soft_w = (9.0 * scale).max(3.0);
                let soft = (1.0 - (d / soft_w).clamp(0.0, 1.0)).powi(2);
                let facing = ((-nx * 0.55) + (-ny * 0.65)) / 0.8505;
                let lit = facing.max(0.0);
                let dark = (-facing).max(0.0);
                let hi = rim * (0.10 + 1.10 * lit) + soft * (0.03 + 0.18 * lit);
                col[0] = (col[0] + (1.0 - col[0]) * (hi * 0.97)).clamp(0.0, 1.0);
                col[1] = (col[1] + (1.0 - col[1]) * (hi * 0.985)).clamp(0.0, 1.0);
                col[2] = (col[2] + (1.0 - col[2]) * hi).clamp(0.0, 1.0);
                let lo = rim * (0.08 + 0.56 * dark) + soft * (0.05 + 0.16 * dark);
                let keep = (1.0 - lo).clamp(0.0, 1.0);
                col[0] *= keep;
                col[1] *= keep;
                col[2] *= keep;
                let base_alpha = if collapsed { 0.68f32 } else { 0.58f32 };
                let glass_alpha = base_alpha + local_adapt * 0.05;
                let edge_a = (rim * (0.55 + 0.45 * lit.max(dark))).clamp(0.0, 1.0);
                let pa = glass_alpha + (1.0 - glass_alpha) * edge_a * 0.92;
                self.fb_rgb[i * 3] = col[0];
                self.fb_rgb[i * 3 + 1] = col[1];
                self.fb_rgb[i * 3 + 2] = col[2];
                self.fb_alpha[i] = cov * pa;
                self.fb_gloss[i * 3] = rf0 * energy;
                self.fb_gloss[i * 3 + 1] = rf1 * energy;
                self.fb_gloss[i * 3 + 2] = rf2 * energy;
            }
        }

        // ---- 内容层 ----
        if collapsed {
            if w < h {
                let cw_i = 5.0f32;
                let ch_i = 18.0f32;
                let x1 = ((w as f32 - cw_i) * 0.5).round();
                for (i, (_, _, color)) in ROWS.iter().enumerate() {
                    let y1 = (8 + i as i32 * 21) as f32;
                    self.draw_pill(w, h, x1, y1, x1 + cw_i, y1 + ch_i, Self::cfrgb(*color));
                }
            } else {
                let cw_i = 18.0f32;
                let ch_i = 5.0f32;
                let y1 = ((h as f32 - ch_i) * 0.5).round();
                for (i, (_, _, color)) in ROWS.iter().enumerate() {
                    let x1 = (8 + i as i32 * 21) as f32;
                    self.draw_pill(w, h, x1, y1, x1 + cw_i, y1 + ch_i, Self::cfrgb(*color));
                }
            }
        } else {
            if self.mask_dirty || self.mask_bright.len() != n {
                self.rebuild_masks(w, h);
                self.mask_dirty = false;
            }
            // 左上角内存清理小胶囊
            self.draw_clean_capsule(w, h);
            self.draw_bars(w, h);
            self.composite_text(w, h);
        }

        // ---- 高光叠加 + 预乘 alpha 写入 DIB ----
        let bits = self.bits;
        for i in 0..n {
            let mut r = self.fb_rgb[i * 3];
            let mut g = self.fb_rgb[i * 3 + 1];
            let mut b = self.fb_rgb[i * 3 + 2];
            let gr = self.fb_gloss[i * 3];
            let gg = self.fb_gloss[i * 3 + 1];
            let gb = self.fb_gloss[i * 3 + 2];
            if gr > 0.0 || gg > 0.0 || gb > 0.0 {
                r = (r + gr).min(1.0);
                g = (g + gg).min(1.0);
                b = (b + gb).min(1.0);
            }
            let a8 = (self.fb_alpha[i] * 255.0 + 0.5) as u32;
            let p = &mut *bits.add(i);
            if a8 == 0 {
                *p = 0;
            } else {
                let r8 = ((r.clamp(0.0, 1.0) * 255.0 + 0.5) as u32).min(255);
                let g8 = ((g.clamp(0.0, 1.0) * 255.0 + 0.5) as u32).min(255);
                let b8 = ((b.clamp(0.0, 1.0) * 255.0 + 0.5) as u32).min(255);
                *p = (a8 << 24)
                    | (((r8 * a8 + 127) / 255) << 16)
                    | (((g8 * a8 + 127) / 255) << 8)
                    | ((b8 * a8 + 127) / 255);
            }
        }
    }

    unsafe fn paint(&mut self) {
        self.ensure_surface(self.w, self.h);
        self.render_frame();
        self.update_layered();
    }

    unsafe fn update_layered(&self) {
        let pt_dst = POINT {
            x: self.x,
            y: self.y,
        };
        let size = SIZE {
            cx: self.w,
            cy: self.h,
        };
        let pt_src = POINT { x: 0, y: 0 };
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER,
            BlendFlags: 0,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA,
        };
        UpdateLayeredWindow(
            self.hwnd,
            null_mut(),
            &pt_dst,
            &size,
            self.dc,
            &pt_src,
            0,
            &blend,
            ULW_ALPHA,
        );
    }

    // ---------- 刷新 ----------
    unsafe fn refresh(&mut self) {
        let nd = self.sampler.sample();
        if self.data.cpu == nd.cpu
            && self.data.mem == nd.mem
            && self.data.gpu == nd.gpu
            && self.data.vram == nd.vram
        {
            return;
        }
        self.data = nd;
        self.mask_dirty = true;
        self.paint();
    }

    // ---------- 折叠 / 展开几何 ----------
    fn edge_and_dist(&self, w: i32, h: i32) -> (Edge, i32) {
        let wa = work_area_for(self.x, self.y, w, h);
        let dists = [
            (Edge::Left, self.x - wa.left),
            (Edge::Top, self.y - wa.top),
            (Edge::Right, wa.right - (self.x + w)),
            (Edge::Bottom, wa.bottom - (self.y + h)),
        ];
        let mut best = dists[0];
        for d in dists.iter().skip(1) {
            if d.1 < best.1 {
                best = *d;
            }
        }
        best
    }

    fn snap_to(&mut self, edge: Edge) {
        let wa = work_area_for(self.x, self.y, EXPANDED_W, EXPANDED_H);
        match edge {
            Edge::Left => {
                self.x = wa.left;
                self.y = self.y.max(wa.top);
            }
            Edge::Right => {
                self.x = wa.right - EXPANDED_W;
                self.y = self.y.max(wa.top);
            }
            Edge::Top => {
                self.x = self.x.max(wa.left);
                self.y = wa.top;
            }
            Edge::Bottom => {
                self.x = self.x.max(wa.left);
                self.y = wa.bottom - EXPANDED_H;
            }
        }
        self.edge = edge;
    }

    fn tab_geo(&self) -> (i32, i32, i32, i32) {
        let wa = work_area_for(self.x, self.y, EXPANDED_W, EXPANDED_H);
        match self.edge {
            Edge::Left | Edge::Right => {
                let tw = TAB_W;
                let th = TAB_LONG;
                let cy = (self.y + EXPANDED_H / 2).clamp(wa.top + 6, wa.bottom - 6);
                let ty = (cy - th / 2).max(wa.top);
                let tx = if self.edge == Edge::Left {
                    wa.left
                } else {
                    wa.right - tw
                };
                (tw, th, tx, ty)
            }
            Edge::Top | Edge::Bottom => {
                let tw = TAB_LONG;
                let th = TAB_W;
                let cx = (self.x + EXPANDED_W / 2).clamp(wa.left + 6, wa.right - 6);
                let tx = cx - tw / 2;
                let ty = if self.edge == Edge::Top {
                    wa.top
                } else {
                    wa.bottom - th
                };
                (tw, th, tx, ty)
            }
        }
    }

    fn expand_geo(&self, edge: Edge, tx: i32, ty: i32, tw: i32, th: i32) -> (i32, i32) {
        let wa = work_area_for(tx, ty, tw, th);
        match edge {
            Edge::Left | Edge::Right => {
                let nx = if edge == Edge::Left {
                    wa.left
                } else {
                    wa.right - EXPANDED_W
                };
                let ny = (ty + th / 2 - EXPANDED_H / 2)
                    .clamp(wa.top, (wa.bottom - EXPANDED_H).max(wa.top));
                (nx, ny)
            }
            Edge::Top | Edge::Bottom => {
                let nx = (tx + tw / 2 - EXPANDED_W / 2)
                    .clamp(wa.left, (wa.right - EXPANDED_W).max(wa.left));
                let ny = if edge == Edge::Top {
                    wa.top
                } else {
                    wa.bottom - EXPANDED_H
                };
                (nx, ny)
            }
        }
    }

    unsafe fn set_collapsed(&mut self, collapsed: bool) {
        let target = if collapsed {
            Mode::Collapsed
        } else {
            Mode::Expanded
        };
        if self.mode == target {
            return;
        }
        self.mode = target;
        if collapsed {
            self.hover_clean = false;
            let (tw, th, tx, ty) = self.tab_geo();
            self.w = tw;
            self.h = th;
            self.x = tx;
            self.y = ty;
        } else {
            let (nx, ny) = self.expand_geo(self.edge, self.x, self.y, self.w, self.h);
            self.w = EXPANDED_W;
            self.h = EXPANDED_H;
            self.x = nx;
            self.y = ny;
        }
        self.paint();
    }

    unsafe fn maybe_collapse(&mut self) -> bool {
        if self.dragging {
            return false;
        }
        let (edge, d) = self.edge_and_dist(EXPANDED_W, EXPANDED_H);
        if d < COLLAPSE_DIST {
            self.snap_to(edge);
            self.set_collapsed(true);
            true
        } else {
            false
        }
    }

    // ---------- 定时器 ----------
    unsafe fn kill_leave_timer(&mut self) {
        if self.leave_timer_active {
            KillTimer(self.hwnd, TIMER_LEAVE);
            self.leave_timer_active = false;
        }
    }

    unsafe fn cursor_inside(&self) -> bool {
        let mut pt = POINT { x: 0, y: 0 };
        GetCursorPos(&mut pt);
        pt.x >= self.x && pt.x < self.x + self.w && pt.y >= self.y && pt.y < self.y + self.h
    }

    unsafe fn arm_mouse_leave(&mut self) {
        let mut tme = TRACKMOUSEEVENT {
            cbSize: size_of::<TRACKMOUSEEVENT>() as DWORD,
            dwFlags: TME_LEAVE,
            hwndTrack: self.hwnd,
            dwHoverTime: 0,
        };
        TrackMouseEvent(&mut tme);
        self.mouse_tracking = true;
    }

    unsafe fn on_timer(&mut self, id: usize) {
        if id == TIMER_REFRESH {
            if let Some((_, t)) = self.clean_result {
                if t.elapsed() >= Duration::from_millis(CLEAN_STATUS_MS) {
                    self.clean_result = None;
                    self.mask_dirty = true;
                    self.paint();
                    // 清理结果展示结束后，若鼠标已不在面板上则此时再收起
                    if self.mode == Mode::Expanded
                        && !self.guide_hold
                        && !self.dragging
                        && !self.cursor_inside()
                    {
                        self.maybe_collapse();
                    }
                }
            }
            self.refresh();
            if self.data.mem >= AUTO_CLEAN_MEM_PCT && !self.clean_running {
                let due = self.last_clean_at.map_or(true, |t| {
                    t.elapsed() >= Duration::from_secs(AUTO_CLEAN_COOLDOWN_SECS)
                });
                if due {
                    crate::log(&format!(
                        "内存清理: 内存占用 {:.0}% 超过 {:.0}%，自动清理",
                        self.data.mem, AUTO_CLEAN_MEM_PCT
                    ));
                    self.start_clean();
                }
            }
        } else if id == TIMER_LEAVE {
            self.leave_timer_active = false;
            if self.guide_hold || self.clean_hold() {
                return;
            }
            // 窗口尺寸变化可能让系统误发 WM_MOUSELEAVE；鼠标仍在窗口内就不折叠
            if self.cursor_inside() {
                if !self.mouse_tracking {
                    self.arm_mouse_leave();
                }
                return;
            }
            self.maybe_collapse();
        }
    }

    // ---------- 鼠标事件 ----------
    unsafe fn update_hover(&mut self, pt: POINT) {
        self.hover_u = ((pt.x - self.x) as f32 / self.w as f32).clamp(0.0, 1.0);
        self.hover_v = ((pt.y - self.y) as f32 / self.h as f32).clamp(0.0, 1.0);
        self.hover_active = true;
    }

    unsafe fn on_mouse_move(&mut self) {
        let mut pt = POINT { x: 0, y: 0 };
        GetCursorPos(&mut pt);
        if self.dragging {
            let dx = pt.x - self.down_x;
            let dy = pt.y - self.down_y;
            if !self.drag_moved && (dx.abs() > self.drag_min() || dy.abs() > self.drag_min()) {
                self.drag_moved = true;
            }
            if self.drag_moved {
                let nx = pt.x - self.offx;
                let ny = pt.y - self.offy;
                if nx != self.x || ny != self.y {
                    self.x = nx;
                    self.y = ny;
                    self.update_hover(pt);
                    self.paint();
                }
            }
            return;
        }
        self.update_hover(pt);
        let in_clean =
            self.mode == Mode::Expanded && Self::hit_clean(pt.x - self.x, pt.y - self.y);
        if in_clean != self.hover_clean {
            self.hover_clean = in_clean;
            self.mask_dirty = true;
            if self.mode == Mode::Expanded {
                self.paint();
            }
        }
        // 鼠标已在窗口内移动：撤销任何待执行的离开折叠
        self.kill_leave_timer();
        if !self.mouse_tracking {
            self.arm_mouse_leave();
            self.on_enter();
        }
    }

    unsafe fn on_enter(&mut self) {
        if self.dragging {
            return;
        }
        self.kill_leave_timer();
        if self.mode == Mode::Collapsed {
            self.set_collapsed(false);
        }
    }

    fn drag_min(&self) -> i32 {
        ((4.0 * self.dpi as f32 / 96.0) as i32).max(4)
    }

    fn clean_hold(&self) -> bool {
        self.clean_running || self.clean_result.is_some()
    }

    unsafe fn on_leave(&mut self) {
        if self.guide_hold
            || self.dragging
            || self.mode == Mode::Collapsed
            || self.clean_hold()
        {
            return;
        }
        self.kill_leave_timer();
        SetTimer(self.hwnd, TIMER_LEAVE, LEAVE_MS, null());
        self.leave_timer_active = true;
    }

    unsafe fn on_mouse_leave_msg(&mut self) {
        self.mouse_tracking = false;
        self.hover_active = false;
        if self.hover_clean {
            self.hover_clean = false;
            self.mask_dirty = true;
            if self.mode == Mode::Expanded {
                self.paint();
            }
        }
        self.on_leave();
    }

    fn hit_clean(x: i32, y: i32) -> bool {
        x >= CLEAN_BTN_L && x <= CLEAN_BTN_R && y >= CLEAN_BTN_T && y <= CLEAN_BTN_B
    }

    unsafe fn start_clean(&mut self) {
        if self.clean_running {
            return;
        }
        self.clean_running = true;
        self.clean_result = None;
        self.last_clean_at = Some(Instant::now());
        self.hover_clean = false;
        self.mask_dirty = true;
        self.paint();
        let hwnd = self.hwnd as isize;
        std::thread::spawn(move || {
            let res = crate::memclean::clean_memory();
            unsafe {
                PostMessageW(hwnd as HWND, WM_CLEAN_DONE, res.freed_mb as WPARAM, 0);
            }
        });
    }

    unsafe fn on_lbutton_down(&mut self, x: i32, y: i32) {
        if self.mode == Mode::Expanded && x > EXPANDED_W - 34 && y < 34 {
            let host = HOST_HWND.load(Ordering::Relaxed);
            if host != 0 {
                PostMessageW(host as HWND, WM_MONITOR_CLOSED, 0, 0);
            }
            DestroyWindow(self.hwnd);
            return;
        }
        if self.mode == Mode::Expanded && Self::hit_clean(x, y) {
            self.start_clean();
            return;
        }
        self.dragging = true;
        self.drag_moved = false;
        self.kill_leave_timer();
        if self.mode == Mode::Collapsed {
            self.set_collapsed(false);
        }
        let mut pt = POINT { x: 0, y: 0 };
        GetCursorPos(&mut pt);
        self.down_x = pt.x;
        self.down_y = pt.y;
        self.offx = pt.x - self.x;
        self.offy = pt.y - self.y;
        SetCapture(self.hwnd);
    }

    unsafe fn on_lbutton_up(&mut self) {
        if !self.dragging {
            return;
        }
        self.dragging = false;
        let moved = self.drag_moved;
        self.drag_moved = false;
        ReleaseCapture();
        if moved {
            self.maybe_collapse();
        }
        // 确保鼠标离开窗口时仍能收到 WM_MOUSELEAVE
        self.arm_mouse_leave();
    }

    unsafe fn on_rbutton_up(&mut self) {
        // 仅右侧悬浮窗提供右键设置，监控窗不弹出菜单
    }
}

unsafe extern "system" fn wndproc(
    hwnd: HWND,
    msg: UINT,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let ptr = APP.load(Ordering::Relaxed);
    if ptr.is_null() {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    let app = &mut *ptr;
    match msg {
        WM_TIMER => {
            app.on_timer(wparam);
            0
        }
        WM_MOUSEMOVE => {
            app.on_mouse_move();
            0
        }
        WM_MOUSELEAVE => {
            app.on_mouse_leave_msg();
            0
        }
        WM_LBUTTONDOWN => {
            let x = (lparam & 0xffff) as i16 as i32;
            let y = ((lparam >> 16) & 0xffff) as i16 as i32;
            app.on_lbutton_down(x, y);
            0
        }
        WM_LBUTTONUP => {
            app.on_lbutton_up();
            0
        }
        WM_RBUTTONUP => {
            app.on_rbutton_up();
            0
        }
        m if m == WM_GUIDE_HOLD => {
            app.guide_hold = wparam != 0;
            if app.guide_hold {
                app.kill_leave_timer();
            } else {
                app.on_leave();
            }
            0
        }
        m if m == WM_GUIDE_EXPAND => {
            app.kill_leave_timer();
            app.set_collapsed(false);
            app.mouse_tracking = false;
            0
        }
        m if m == WM_CLEAN_DONE => {
            app.clean_running = false;
            app.clean_result = Some((wparam as u64, Instant::now()));
            app.mask_dirty = true;
            app.kill_leave_timer();
            app.paint();
            0
        }
        WM_CAPTURECHANGED => {
            app.dragging = false;
            app.drag_moved = false;
            0
        }
        WM_ERASEBKGND => 1,
        WM_DESTROY => {
            MON_HWND.store(0, Ordering::Relaxed);
            PostQuitMessage(0);
            0
        }
        WM_PAINT => DefWindowProcW(hwnd, msg, wparam, lparam),
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

fn run() {
    unsafe {
        // DPI: per-monitor v2
        SetProcessDpiAwarenessContext((-4isize) as *mut c_void);

        let hinstance = GetModuleHandleW(null());
        let class_name = wide("FloatingToolsMonitor");
        let wc = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as UINT,
            style: 0,
            lpfnWndProc: Some(wndproc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinstance,
            hIcon: null_mut(),
            hCursor: LoadCursorW(null_mut(), 32512 as LPCWSTR),
            hbrBackground: null_mut(),
            lpszMenuName: null(),
            lpszClassName: class_name.as_ptr(),
            hIconSm: null_mut(),
        };
        RegisterClassExW(&wc);

        let mut app = App::new_initial();

        let hwnd = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            class_name.as_ptr(),
            wide("玻璃小组件").as_ptr(),
            WS_POPUP,
            app.x,
            app.y,
            app.w,
            app.h,
            null_mut(),
            null_mut(),
            hinstance,
            null_mut(),
        );
        if hwnd.is_null() {
            return;
        }
        app.hwnd = hwnd;
        MON_HWND.store(hwnd as isize, Ordering::Relaxed);


        let app_ptr: *mut App = &mut *app;
        APP.store(app_ptr, Ordering::Relaxed);

        // 首次绘制 + 显示（不抢焦点）
        app.paint();
        ShowWindow(hwnd, SW_SHOWNOACTIVATE);

        // 数据刷新 + 液态玻璃动画
        app.refresh();
        SetTimer(hwnd, TIMER_REFRESH, REFRESH_MS, null());

        let mut msg: MSG = zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sampling_works() {
        let mut s = Sampler::new();
        let a = s.sample();
        println!("t0: cpu={:.1} mem={:.1}", a.cpu, a.mem);
        std::thread::sleep(std::time::Duration::from_millis(400));
        let b = s.sample();
        println!(
            "t1: cpu={:.1} mem={:.1} gpu={:?} vram={:?}",
            b.cpu, b.mem, b.gpu, b.vram
        );
        assert!((0.0..=100.0).contains(&b.cpu));
        assert!((0.0..=100.0).contains(&b.mem));
        if let Some(g) = b.gpu {
            assert!((0.0..=100.0).contains(&g));
        }
        if let Some(v) = b.vram {
            assert!((0.0..=100.0).contains(&v));
        }
    }
}
