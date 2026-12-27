#![cfg_attr(not(test), windows_subsystem = "windows")]
#![allow(non_snake_case)]

mod glass;
mod memclean;
mod monitor;
mod taskbar;
mod desktop;
mod win32;

use glass::GlassRenderer;
use std::ffi::c_void;
use std::fs::{self, OpenOptions};
use std::io::Write as IoWrite;
use std::mem::{size_of, zeroed};
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicBool, AtomicPtr, AtomicU64, Ordering};
use std::sync::Mutex;
use win32::*;

// ---------- 配置 ----------
const WIN_W_DIP: f64 = 70.0;
const WIN_H_DIP: f64 = 272.0;
const BODY_LEFT_DIP: f64 = 4.0;
const BODY_RIGHT_DIP: f64 = 69.0;
const BODY_TOP_DIP: f64 = 4.0;
const BODY_BOT_DIP: f64 = 268.0;
const BODY_SLANT_DIP: f64 = 18.0;
const BODY_CUT_DIP: f64 = 16.0;
const START_FOLDED: bool = true;
const SHOW_DELAY_MS: u64 = 225;
const SHOW_DELAY_BUSY_MS: u64 = 800;
const HIDE_DELAY_MS: u64 = 450;
const CLICK_GUARD_MS: u64 = 125;
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

const C_BORDER: u32 = 0x0A0C18;
const C_PANEL: u32 = 0x171B2E;
const C_HOVER: u32 = 0x2A3150;
const C_ICON: u32 = 0xEEF3FF;
const C_TEXT: u32 = 0xA9B4D0;
const C_SLEEP: u32 = 0xF6AD55;
const C_SCREEN: u32 = 0x63B3ED;
const C_IGPU: u32 = 0x4FD1C5;
const C_DGPU: u32 = 0xFF6B8B;

const TIMER_DOCK: usize = 1;
const TIMER_ANIM: usize = 2;
const TIMER_DIALOG_ANIM: usize = 3;
const TIMER_TASKBAR: usize = 4;
const TASKBAR_TICK_MS: UINT = 250;
const DIALOG_ANIM_MS: f32 = 150.0;
const WM_MONITOR_MENU: UINT = WM_APP + 10;
const WM_APP_STARTUP: UINT = WM_APP + 20;
const WM_MONITOR_CLOSED: UINT = WM_APP + 11;
const WM_TASKBAR_EVENT: UINT = WM_APP + 12;

#[derive(Clone, Copy, PartialEq)]
enum Edge {
    Left,
    Right,
    Top,
    Bottom,
}

#[derive(Clone, Copy, PartialEq)]
enum IconKind {
    Bolt,
    Chip,
    Moon,
    Power,
}

struct ButtonDef {
    tag: &'static str,
    kind: IconKind,
    badge: &'static str,
    glyph: &'static str,
    glyph_font: &'static str,
    glyph_px: f32,
    accent: u32,
}

const BUTTONS: [ButtonDef; 4] = [
    ButtonDef {
        tag: "dgpu",
        kind: IconKind::Bolt,
        badge: "独",
        glyph: "",
        glyph_font: "",
        glyph_px: 0.0,
        accent: C_DGPU,
    },
    ButtonDef {
        tag: "igpu",
        kind: IconKind::Chip,
        badge: "核",
        glyph: "",
        glyph_font: "",
        glyph_px: 0.0,
        accent: C_IGPU,
    },
    ButtonDef {
        tag: "sleep",
        kind: IconKind::Moon,
        badge: "休",
        glyph: "",
        glyph_font: "",
        glyph_px: 0.0,
        accent: C_SLEEP,
    },
    ButtonDef {
        tag: "screen",
        kind: IconKind::Power,
        badge: "屏",
        glyph: "",
        glyph_font: "",
        glyph_px: 0.0,
        accent: C_SCREEN,
    },
];

fn px(v: f64, s: f64) -> i32 {
    let x = v * s;
    let fl = x.floor();
    let diff = x - fl;
    let r = if (diff - 0.5).abs() < 1e-9 {
        if (fl as i64) % 2 == 0 {
            fl
        } else {
            fl + 1.0
        }
    } else {
        x.round()
    };
    r as i32
}

fn colorref(hex: u32) -> u32 {
    let r = (hex >> 16) & 0xFF;
    let g = (hex >> 8) & 0xFF;
    let b = hex & 0xFF;
    r | (g << 8) | (b << 16)
}

fn accent_rgb(hex: u32) -> (u8, u8, u8) {
    (
        ((hex >> 16) & 0xFF) as u8,
        ((hex >> 8) & 0xFF) as u8,
        (hex & 0xFF) as u8,
    )
}

// ---------- 日志 ----------
fn log(msg: &str) {
    let path = std::env::temp_dir().join("玻璃小组件.log");
    let mut st = SYSTEMTIME::default();
    unsafe {
        GetLocalTime(&mut st);
    }
    let line = format!(
        "[{:02}:{:02}:{:02}] {}\r\n",
        st.wHour, st.wMinute, st.wSecond, msg
    );
    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(path) {
        let _ = f.write_all(line.as_bytes());
    }
}

fn show_tip(text: &str, title: &str, scale: f64, dpi: u32) {
    let _ = show_glass_dialog(title, text, "确定", None, scale, dpi);
}

// ---------- 几何 / 显示器 ----------
fn monitor_rect_from_point(px: i32, py: i32) -> (RECT, RECT) {
    unsafe {
        let mon = MonitorFromPoint(
            POINT {
                x: px,
                y: py,
            },
            MONITOR_DEFAULTTONEAREST,
        );
        let mut mi: MONITORINFO = zeroed();
        mi.cbSize = size_of::<MONITORINFO>() as DWORD;
        if GetMonitorInfoW(mon, &mut mi) == 0 {
            let r = RECT {
                left: 0,
                top: 0,
                right: 1920,
                bottom: 1080,
            };
            return (r, r);
        }
        (mi.rcMonitor, mi.rcWork)
    }
}

fn work_area_for_rect(x: i32, y: i32, w: i32, h: i32) -> RECT {
    let (_, work) = monitor_rect_from_point(x + w / 2, y + h / 2);
    work
}

// ---------- 基础小工具 ----------
fn cursor_pos() -> POINT {
    let mut pt = POINT::default();
    unsafe {
        GetCursorPos(&mut pt);
    }
    pt
}

fn lparam_xy(lparam: LPARAM) -> (i32, i32) {
    let x = (lparam & 0xffff) as i16 as i32;
    let y = ((lparam >> 16) & 0xffff) as i16 as i32;
    (x, y)
}

fn class_name_of(hwnd: HWND) -> String {
    if hwnd.is_null() {
        return String::new();
    }
    let mut buf = [0u16; 256];
    let n = unsafe { GetClassNameW(hwnd, buf.as_mut_ptr(), buf.len() as i32) };
    if n <= 0 {
        return String::new();
    }
    String::from_utf16_lossy(&buf[..n as usize])
}

fn is_desktop_class(c: &str) -> bool {
    matches!(
        c,
        "Progman"
            | "WorkerW"
            | "SHELLDLL_DefView"
            | "SysListView32"
            | "DirectUIHWND"
            | "SysHeader32"
    )
}

fn is_desktop_at(x: i32, y: i32) -> bool {
    unsafe {
        let h = WindowFromPoint(POINT { x, y });
        if h.is_null() {
            return false;
        }
        if is_desktop_class(&class_name_of(h)) {
            return true;
        }
        let p = GetAncestor(h, GA_PARENT);
        if !p.is_null() && is_desktop_class(&class_name_of(p)) {
            return true;
        }
        let r = GetAncestor(h, GA_ROOT);
        if !r.is_null() && is_desktop_class(&class_name_of(r)) {
            return true;
        }
        false
    }
}

fn idle_milliseconds() -> u32 {
    unsafe {
        let mut li = LASTINPUTINFO {
            cbSize: size_of::<LASTINPUTINFO>() as u32,
            dwTime: 0,
        };
        if GetLastInputInfo(&mut li) == 0 {
            return 0;
        }
        GetTickCount().wrapping_sub(li.dwTime)
    }
}

// ---------- 图标 / 文字内容层 ----------
unsafe fn create_font(face: &str, px_height: i32, bold: bool) -> HFONT {
    let h = -(px_height.max(1));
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

unsafe fn fill_rect_hex(hdc: HDC, l: i32, t: i32, r: i32, b: i32, hex: u32) {
    let rc = RECT {
        left: l,
        top: t,
        right: r,
        bottom: b,
    };
    let br = CreateSolidBrush(colorref(hex));
    FillRect(hdc, &rc, br);
    DeleteObject(br);
}

unsafe fn draw_text_hex(
    hdc: HDC,
    text: &str,
    font: HFONT,
    hex: u32,
    rect: &mut RECT,
    flags: UINT,
) {
    let old = SelectObject(hdc, font);
    SetTextColor(hdc, colorref(hex));
    SetBkMode(hdc, TRANSPARENT);
    let wt = wide(text);
    DrawTextW(hdc, wt.as_ptr(), -1, rect, flags);
    SelectObject(hdc, old);
}

unsafe fn disable_dwm_frame(hwnd: HWND) {
    // 关闭 DWM 非客户区渲染/圆角/边框，避免分层窗口在亮背景上出现系统阴影黑框
    let policy: u32 = 1; // DWMNCRP_DISABLED
    DwmSetWindowAttribute(hwnd, 2, &policy as *const u32 as *const c_void, 4);
    let pref: u32 = 1; // DWMWCP_DONOTROUND
    DwmSetWindowAttribute(hwnd, 33, &pref as *const u32 as *const c_void, 4);
    let bc: u32 = 0xFFFF_FFFE; // DWMWA_COLOR_NONE
    DwmSetWindowAttribute(hwnd, 34, &bc as *const u32 as *const c_void, 4);
}

fn blend_premul(content: &mut [u8], w: i32, x: i32, y: i32, rgb: (u8, u8, u8), cov: f32) {
    if cov <= 0.0 {
        return;
    }
    let i = ((y * w + x) * 4) as usize;
    let inv = 1.0 - cov.min(1.0);
    let sr = rgb.0 as f32 * cov;
    let sg = rgb.1 as f32 * cov;
    let sb = rgb.2 as f32 * cov;
    let db = content[i] as f32;
    let dg = content[i + 1] as f32;
    let dr = content[i + 2] as f32;
    let da = content[i + 3] as f32;
    content[i] = (sb + db * inv).clamp(0.0, 255.0).round() as u8;
    content[i + 1] = (sg + dg * inv).clamp(0.0, 255.0).round() as u8;
    content[i + 2] = (sr + dr * inv).clamp(0.0, 255.0).round() as u8;
    content[i + 3] = (255.0 * cov + da * inv).clamp(0.0, 255.0).round() as u8;
}

fn seg_dist(px: f32, py: f32, ax: f32, ay: f32, bx: f32, by: f32) -> f32 {
    let ex = bx - ax;
    let ey = by - ay;
    let len2 = ex * ex + ey * ey;
    let mut t = 0.0;
    if len2 > 1e-8 {
        t = ((px - ax) * ex + (py - ay) * ey) / len2;
        t = t.clamp(0.0, 1.0);
    }
    let qx = ax + t * ex;
    let qy = ay + t * ey;
    let dx = px - qx;
    let dy = py - qy;
    (dx * dx + dy * dy).sqrt()
}

fn rrect_sdf_dip(px: f32, py: f32, cx: f32, cy: f32, hw: f32, hh: f32, r: f32) -> f32 {
    let rr = r.min(hw).min(hh).max(0.0);
    let qx = (px - cx).abs() - (hw - rr);
    let qy = (py - cy).abs() - (hh - rr);
    let ox = qx.max(0.0);
    let oy = qy.max(0.0);
    (ox * ox + oy * oy).sqrt() + qx.max(qy).min(0.0) - rr
}

fn bolt_sdf(dx: f32, dy: f32, k: f32) -> f32 {
    const P: [(f32, f32); 6] = [
        (2.4, -12.0),
        (-7.8, 1.5),
        (-1.5, 1.5),
        (-2.4, 12.0),
        (7.8, -1.5),
        (1.5, -1.5),
    ];
    let x = dx / k;
    let y = dy / k;
    let mut best = f32::MAX;
    for i in 0..6 {
        let j = (i + 1) % 6;
        let d = seg_dist(x, y, P[i].0, P[i].1, P[j].0, P[j].1);
        if d < best {
            best = d;
        }
    }
    best * k - 1.1
}

fn chip_sdf(dx: f32, dy: f32, k: f32) -> f32 {
    let x = dx / k;
    let y = dy / k;
    let outer = rrect_sdf_dip(x, y, 0.0, 0.0, 8.0, 8.0, 2.8).abs() - 1.0;
    let inner = rrect_sdf_dip(x, y, 0.0, 0.0, 3.0, 3.0, 1.2);
    let mut pins = f32::MAX;
    for off in [-5.0f32, 0.0, 5.0] {
        pins = pins.min(seg_dist(x, y, off, -8.0, off, -11.0) - 1.0);
        pins = pins.min(seg_dist(x, y, off, 8.0, off, 11.0) - 1.0);
        pins = pins.min(seg_dist(x, y, -8.0, off, -11.0, off) - 1.0);
        pins = pins.min(seg_dist(x, y, 8.0, off, 11.0, off) - 1.0);
    }
    outer.min(inner).min(pins) * k
}

// 圆弧到点的精确距离（圆弧角度区间 [a0,a1] 逆时针，端点即牙尖，自带圆头）
fn arc_dist(dx: f32, dy: f32, cx: f32, cy: f32, r: f32, a0: f32, a1: f32) -> f32 {
    const PI: f32 = std::f32::consts::PI;
    let x = dx - cx;
    let y = dy - cy;
    let mut ang = y.atan2(x);
    let two = 2.0 * PI;
    while ang < a0 {
        ang += two;
    }
    while ang > a0 + two {
        ang -= two;
    }
    if ang >= a0 && ang <= a1 {
        ((x * x + y * y).sqrt() - r).abs()
    } else {
        let e0x = cx + r * a0.cos();
        let e0y = cy + r * a0.sin();
        let e1x = cx + r * a1.cos();
        let e1y = cy + r * a1.sin();
        let d0 = ((dx - e0x) * (dx - e0x) + (dy - e0y) * (dy - e0y)).sqrt();
        let d1 = ((dx - e1x) * (dx - e1x) + (dy - e1y) * (dy - e1y)).sqrt();
        d0.min(d1)
    }
}

// 月牙：外圆弧 + 内圆弧闭合描边（空心），两段弧都精确求距；牙尖额外加小圆帽圆润
fn moon_sdf(dx: f32, dy: f32, k: f32) -> f32 {
    const PI: f32 = std::f32::consts::PI;
    let r_out = 11.0f32 * k;
    let r_in = 12.0f32 * k;
    let off_x = 8.0f32 * k;
    let a = (off_x * off_x + r_out * r_out - r_in * r_in) / (2.0 * off_x);
    let h = (r_out * r_out - a * a).max(0.0).sqrt();
    let tb_out = h.atan2(a);
    let tb_in = h.atan2(a - off_x);
    let two = 2.0 * PI;
    let d_out = arc_dist(dx, dy, 0.0, 0.0, r_out, tb_out, two - tb_out);
    let d_in = arc_dist(dx, dy, off_x, 0.0, r_in, tb_in, two - tb_in);
    // 两段圆弧在牙尖共用端点，圆头描边的自然圆角半径 = 半线宽（1.2 DIP），不再额外加圆帽
    d_out.min(d_in) - 1.2
}

// 电源/关屏图标：顶部开口圆环 + 圆头竖线，线宽 2.4 DIP（比原字体图标略粗）
fn power_sdf(dx: f32, dy: f32, k: f32) -> f32 {
    const PI: f32 = std::f32::consts::PI;
    let hw = 1.2f32;
    let r_ring = 8.0f32;
    let x = dx / k;
    let y = dy / k - 1.0; // 圆环中心在 (0, 1.0 DIP)（按 k 缩放后）
    let r = (x * x + y * y).sqrt();
    let theta = y.atan2(x);
    let top = -PI / 2.0;
    let mut d = theta - top;
    while d > PI {
        d -= 2.0 * PI;
    }
    while d < -PI {
        d += 2.0 * PI;
    }
    let gap = 0.628_318_6f32; // 36 deg，顶部开口约 72 度
    let ring_dist = if d.abs() <= gap {
        let mut best = f32::MAX;
        for sg in [-1.0f32, 1.0f32] {
            let ang = top + sg * gap;
            let ex = r_ring * ang.cos();
            let ey = r_ring * ang.sin();
            let dd = ((x - ex) * (x - ex) + (y - ey) * (y - ey)).sqrt();
            if dd < best {
                best = dd;
            }
        }
        best
    } else {
        (r - r_ring).abs()
    };
    let ring_sdf = ring_dist * k - hw;
    let stem_top = -10.2f32;
    let stem_bot = -1.5f32;
    let oy = dy / k;
    let py = oy.clamp(stem_top, stem_bot);
    let stem_sdf = ((x * x + (oy - py) * (oy - py)).sqrt()) * k - hw;
    ring_sdf.min(stem_sdf)
}

unsafe fn draw_vector_icon(
    content: &mut [u8],
    w: i32,
    h: i32,
    icx: f32,
    icy: f32,
    kind: IconKind,
    s: f32,
) {
    let r = 16.0 * s;
    let x0 = ((icx - r).floor() as i32).max(0);
    let y0 = ((icy - r).floor() as i32).max(0);
    let x1 = ((icx + r).ceil() as i32).min(w - 1);
    let y1 = ((icy + r).ceil() as i32).min(h - 1);
    let (cr, cg, cb) = accent_rgb(C_ICON);
    for yy in y0..=y1 {
        for xx in x0..=x1 {
            let px = xx as f32 + 0.5;
            let py = yy as f32 + 0.5;
            let dx = (px - icx) / s;
            let dy = (py - icy) / s;
            // 各图标按视觉重量单独缩放：芯片略收、电源略放，使四个图标看起来一样大
            let sdf = match kind {
                IconKind::Bolt => bolt_sdf(dx, dy, 0.88),
                IconKind::Chip => chip_sdf(dx, dy, 0.83),
                IconKind::Moon => moon_sdf(dx, dy, 0.92),
                IconKind::Power => power_sdf(dx, dy, 1.10),
            };
            let cov = (0.5 - sdf * s).clamp(0.0, 1.0);
            if cov > 0.0 {
                blend_premul(content, w, xx, yy, (cr, cg, cb), cov);
            }
        }
    }
}

fn icon_center(i: usize, s: f32) -> (f32, f32) {
    let top_y = BODY_TOP_DIP as f32 * s;
    let bot_y = BODY_BOT_DIP as f32 * s;
    let slice_h = (bot_y - top_y) / 4.0;
    let center_x = ((BODY_LEFT_DIP + BODY_RIGHT_DIP) / 2.0) as f32 * s;
    let cy = top_y + i as f32 * slice_h;
    let mid_y = cy + slice_h / 2.0 - 1.0 * s;
    let icx = center_x + 1.0 * s;
    let mut icy = mid_y;
    if i == 0 {
        icy = mid_y + 2.0 * s;
    } else if i == 3 {
        icy = mid_y - 1.0 * s;
    }
    (icx, icy)
}

unsafe fn build_content_layer(scale: f64, w: i32, h: i32) -> Vec<u8> {
    let mut content = vec![0u8; (w * h * 4) as usize];
    let s = scale as f32;

    // 矢量图标：闪电 / 芯片 / 月牙 / 电源
    for i in 0..4 {
        let (icx, icy) = icon_center(i, s);
        draw_vector_icon(&mut content, w, h, icx, icy, BUTTONS[i].kind, s);
    }

    // 文字掩码：GDI 画到白色掩码 DIB，再按覆盖率叠到内容层
    let screen = GetDC(null_mut());
    let mask_dc = CreateCompatibleDC(screen);
    let mut bi = BITMAPINFOHEADER {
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
    };
    let mut mask_bits_ptr: *mut c_void = null_mut();
    let mask_bmp = CreateDIBSection(
        mask_dc,
        &mut bi,
        DIB_RGB_COLORS,
        &mut mask_bits_ptr,
        null_mut(),
        0,
    );
    let mask_old = SelectObject(mask_dc, mask_bmp);
    ReleaseDC(null_mut(), screen);
    let mask_bits = mask_bits_ptr as *mut u32;
    let n_bytes = (w * h * 4) as usize;
    let n_pix = (w * h) as usize;
    let (icon_r, icon_g, icon_b) = accent_rgb(C_ICON);

    // ---- 文字遮蔽层：右下角单字（加粗微软雅黑，颜色取各按钮强调色）----
    std::ptr::write_bytes(mask_bits as *mut u8, 0, n_bytes);
    let f_badge = create_font("Microsoft YaHei UI", (10.5 * s).round() as i32, true);
    for i in 0..4 {
        let (icx, icy) = icon_center(i, s);
        let bx = icx + 17.0 * s;
        let by = icy + 10.5 * s;
        let mut rc = RECT {
            left: (bx - 10.0 * s).round() as i32,
            top: (by - 9.0 * s).round() as i32,
            right: (bx + 10.0 * s).round() as i32,
            bottom: (by + 9.0 * s).round() as i32,
        };
        draw_text_hex(
            mask_dc,
            BUTTONS[i].badge,
            f_badge,
            0xFFFFFF,
            &mut rc,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
        );
    }
    DeleteObject(f_badge);

    let top_y = BODY_TOP_DIP as f32 * s;
    let bot_y = BODY_BOT_DIP as f32 * s;
    let slice_h = (bot_y - top_y) / 4.0;
    for y in 0..h {
        let py = y as f32 + 0.5;
        let slice = (((py - top_y) / slice_h).floor() as i32).clamp(0, 3) as usize;
        let (br, bg, bb) = accent_rgb(BUTTONS[slice].accent);
        for x in 0..w {
            let p = *mask_bits.add((y * w + x) as usize);
            let cov = ((p >> 16) & 0xFF) as f32 / 255.0;
            if cov > 0.0 {
                blend_premul(&mut content, w, x, y, (br, bg, bb), cov);
            }
        }
    }
    let _ = n_pix;

    SelectObject(mask_dc, mask_old);
    DeleteObject(mask_bmp);
    DeleteDC(mask_dc);
    content
}

// ---------- 玻璃圆角弹窗 ----------
#[derive(Clone, Copy)]
struct HoverAnim {
    cur: f32,
    from: f32,
    to: f32,
    start: std::time::Instant,
}

impl HoverAnim {
    fn new() -> Self {
        Self {
            cur: 0.0,
            from: 0.0,
            to: 0.0,
            start: std::time::Instant::now(),
        }
    }
    fn retarget(&mut self, target: f32) -> bool {
        if (self.to - target).abs() < 0.0005 {
            return false;
        }
        self.from = self.cur;
        self.to = target;
        self.start = std::time::Instant::now();
        true
    }
    fn tick(&mut self) -> bool {
        if (self.cur - self.to).abs() < 0.0005 {
            self.cur = self.to;
            return false;
        }
        let t = (self.start.elapsed().as_secs_f32() * 1000.0 / DIALOG_ANIM_MS).clamp(0.0, 1.0);
        let eased = 1.0 - (1.0 - t).powi(3); // ease-out cubic
        let prev = self.cur;
        self.cur = self.from + (self.to - self.from) * eased;
        if t >= 1.0 {
            self.cur = self.to;
        }
        (self.cur - prev).abs() > 0.0001
    }
}

struct DialogState {
    heading: String,
    display_message: String,
    lines: usize,
    ok_label: String,
    cancel_label: Option<String>,
    hover_btn: i32, // 0 无 / 1 确认 / 2 取消
    hover_anim: [HoverAnim; 2], // 0 确认 / 1 取消
    mouse_tracking: bool,
    prev_enter: bool,
    prev_esc: bool,
    last_bg_refresh: std::time::Instant,
    last_main_refresh: std::time::Instant,
    result: bool,
    closed: bool,
    dw: i32,
    dh: i32,
    x: i32,
    y: i32,
    scale: f64,
    dpi: u32,
    glass: GlassRenderer,
}

static DIALOG: AtomicPtr<DialogState> = AtomicPtr::new(null_mut());
static MODAL_OPEN: AtomicBool = AtomicBool::new(false);

/// 桌面弹出菜单期间冻结主窗口定时器，避免抓屏重绘把菜单烤进格子玻璃背景造成卡顿/光晕残留
pub fn set_modal_open(open: bool) {
    MODAL_OPEN.store(open, Ordering::Relaxed);
}

struct DialogLayout {
    title: RECT,
    msg: RECT,
    ok: RECT,
    cancel: Option<RECT>,
}

fn in_rect(rc: &RECT, x: i32, y: i32) -> bool {
    x >= rc.left && x < rc.right && y >= rc.top && y < rc.bottom
}

fn dialog_layout(st: &DialogState) -> DialogLayout {
    let s = st.scale;
    let pad_x = px(14.0, s);
    let title_top = px(24.0, s);
    let title_h = px(34.0, s);
    let gap1 = px(12.0, s);
    let msg_top = title_top + title_h + gap1;
    let btn_h = px(32.0, s);
    let btn_w = px(112.0, s);
    let btn_gap = px(16.0, s);
    let bottom = px(24.0, s);
    let btn_y = st.dh - bottom - btn_h;
    let msg_bottom = (btn_y - px(24.0, s)).max(msg_top + px(18.0, s));
    let title = RECT {
        left: pad_x,
        top: title_top,
        right: st.dw - pad_x,
        bottom: title_top + title_h,
    };
    let msg = RECT {
        left: pad_x,
        top: msg_top,
        right: st.dw - pad_x,
        bottom: msg_bottom,
    };
    let (ok, cancel) = if st.cancel_label.is_some() {
        let total = 2 * btn_w + btn_gap;
        let left = (st.dw - total) / 2;
        (
            RECT {
                left,
                top: btn_y,
                right: left + btn_w,
                bottom: btn_y + btn_h,
            },
            Some(RECT {
                left: left + btn_w + btn_gap,
                top: btn_y,
                right: left + 2 * btn_w + btn_gap,
                bottom: btn_y + btn_h,
            }),
        )
    } else {
        let left = (st.dw - btn_w) / 2;
        (
            RECT {
                left,
                top: btn_y,
                right: left + btn_w,
                bottom: btn_y + btn_h,
            },
            None,
        )
    };
    DialogLayout { title, msg, ok, cancel }
}

fn wrap_dialog_message(message: &str, width_dip: f64) -> (String, usize) {
    let usable = (width_dip - 28.0).max(80.0);
    let char_w = 9.5 * 96.0 / 72.0; // 9.5pt 中文字符约 12.67 DIP
    let per_line = ((usable / (char_w * 0.98)).floor() as usize).max(8);
    let mut lines: Vec<String> = Vec::new();
    for raw in message.split('\n') {
        if raw.is_empty() {
            lines.push(String::new());
            continue;
        }
        let chars: Vec<char> = raw.chars().collect();
        let mut idx = 0usize;
        while idx < chars.len() {
            let end = (idx + per_line).min(chars.len());
            lines.push(chars[idx..end].iter().collect());
            idx = end;
        }
    }
    if lines.is_empty() {
        lines.push(String::new());
    }
    let count = lines.len();
    (lines.join("\n"), count)
}

unsafe fn draw_glass_button(
    content: &mut [u8],
    w: i32,
    h: i32,
    rect: &RECT,
    radius: f32,
    scale: f32,
    hover: f32,
    primary: bool,
    light_bg: bool,
) {
    let x1 = rect.left as f32;
    let y1 = rect.top as f32;
    let x2 = rect.right as f32;
    let y2 = rect.bottom as f32;
    let cx = (x1 + x2) * 0.5;
    let cy = (y1 + y2) * 0.5;
    let hw = (x2 - x1) * 0.5;
    let hh = (y2 - y1) * 0.5;
    let hov = hover.clamp(0.0, 1.0);

    // 常态：无底色高透玻璃（内部完全透出弹窗玻璃，只留亮边与高光）
    // 悬停：叠加亮彩色透明玻璃 + 外发光
    // 悬停亮彩色：确认（重启/休眠）红色，取消蓝色
    let (tr, tg, tb, br, bg, bb, tint_a, glow_r, glow_g, glow_b) = if primary {
        (
            255.0f32, 155.0f32, 155.0f32, 225.0f32, 45.0f32, 65.0f32, 0.42f32, 255.0f32,
            86.0f32, 96.0f32,
        )
    } else {
        (
            150.0f32, 215.0f32, 255.0f32, 35.0f32, 130.0f32, 250.0f32, 0.42f32, 86.0f32,
            170.0f32, 255.0f32,
        )
    };
    let fill_a = tint_a * hov;
    let gloss_peak = 0.26 + 0.10 * hov;
    let rim_a = if light_bg {
        0.44 + 0.45 * hov
    } else {
        0.60 + 0.32 * hov
    };
    let bot_shade = 0.03 + 0.06 * hov;

    // 投影
    let sh_off_y = (2.0 + 6.0 * hov) * scale;
    let sh_blur = (6.0 + 7.0 * hov) * scale;
    let sh_alpha = 0.08 + 0.26 * hov;
    let scx = cx;
    let scy = cy + sh_off_y;
    let shadow_reach = sh_blur + 2.0;
    let sx0 = ((cx - hw - shadow_reach).floor() as i32).max(0);
    let sx1 = ((cx + hw + shadow_reach).ceil() as i32).min(w);
    let sy0 = ((scy - hh - shadow_reach).floor() as i32).max(0);
    let sy1 = ((scy + hh + shadow_reach).ceil() as i32).min(h);
    for y in sy0..sy1 {
        for x in sx0..sx1 {
            let px_ = x as f32 + 0.5;
            let py_ = y as f32 + 0.5;
            let d_btn = rrect_sdf_dip(px_, py_, cx, cy, hw, hh, radius);
            if d_btn < 0.0 {
                continue; // 无底色按钮内部不叠投影，保持高透
            }
            let d = rrect_sdf_dip(px_, py_, scx, scy, hw, hh, radius);
            if d >= sh_blur {
                continue;
            }
            let t = ((d + sh_blur) / (2.0 * sh_blur)).clamp(0.0, 1.0);
            let sc = 1.0 - t * t * (3.0 - 2.0 * t);
            if sc > 0.0 {
                blend_premul(content, w, x, y, (4, 6, 12), sc * sh_alpha);
            }
        }
    }

    // 悬停外发光
    if hov > 0.001 {
        let glow_r_px = (11.0 * scale).max(5.0);
        let reach = glow_r_px + 1.0;
        let gx0 = ((cx - hw - reach).floor() as i32).max(0);
        let gx1 = ((cx + hw + reach).ceil() as i32).min(w);
        let gy0 = ((cy - hh - reach).floor() as i32).max(0);
        let gy1 = ((cy + hh + reach).ceil() as i32).min(h);
        for y in gy0..gy1 {
            for x in gx0..gx1 {
                let px_ = x as f32 + 0.5;
                let py_ = y as f32 + 0.5;
                let d = rrect_sdf_dip(px_, py_, cx, cy, hw, hh, radius);
                let dist = d.max(0.0);
                if dist >= glow_r_px {
                    continue;
                }
                let fall = 1.0 - dist / glow_r_px;
                let ga = fall * fall * 0.62 * hov;
                if ga > 0.001 {
                    blend_premul(
                        content,
                        w,
                        x,
                        y,
                        (glow_r as u8, glow_g as u8, glow_b as u8),
                        ga,
                    );
                }
            }
        }
    }

    // 本体：常态只画高光/内阴影/亮边；悬停叠加彩色透明玻璃
    let x0 = rect.left.max(0);
    let xend = rect.right.min(w);
    let y0 = rect.top.max(0);
    let yend = rect.bottom.min(h);
    let rim_w = (0.65 * scale).max(0.6);
    let rh = (y2 - y1).max(1.0);
    let hov_rim_r = (255.0 * 0.45 + glow_r * 0.55) as u8;
    let hov_rim_g = (255.0 * 0.45 + glow_g * 0.55) as u8;
    let hov_rim_b = (255.0 * 0.45 + glow_b * 0.55) as u8;
    let (rest_rim_r, rest_rim_g, rest_rim_b): (u8, u8, u8) = if light_bg {
        (72, 102, 150)
    } else {
        (235, 244, 255)
    };
    let rim_r = (rest_rim_r as f32 * (1.0 - hov) + hov_rim_r as f32 * hov) as u8;
    let rim_g = (rest_rim_g as f32 * (1.0 - hov) + hov_rim_g as f32 * hov) as u8;
    let rim_b = (rest_rim_b as f32 * (1.0 - hov) + hov_rim_b as f32 * hov) as u8;
    for y in y0..yend {
        for x in x0..xend {
            let px_ = x as f32 + 0.5;
            let py_ = y as f32 + 0.5;
            let d = rrect_sdf_dip(px_, py_, cx, cy, hw, hh, radius);
            let cov = (0.5 - d).clamp(0.0, 1.0);
            if cov <= 0.0 {
                continue;
            }
            let gy = ((py_ - y1) / rh).clamp(0.0, 1.0);
            if fill_a > 0.001 {
                let fr = (tr + (br - tr) * gy).clamp(0.0, 255.0) as u8;
                let fg = (tg + (bg - tg) * gy).clamp(0.0, 255.0) as u8;
                let fb = (tb + (bb - tb) * gy).clamp(0.0, 255.0) as u8;
                blend_premul(content, w, x, y, (fr, fg, fb), cov * fill_a);
            }
            let gloss = cov * (1.0 - gy).powi(2) * gloss_peak;
            if gloss > 0.001 {
                blend_premul(content, w, x, y, (255, 255, 255), gloss);
            }
            let bot = cov * gy * gy * bot_shade;
            if bot > 0.001 {
                blend_premul(content, w, x, y, (0, 0, 0), bot);
            }
            let rim = (rim_w + 0.5 - d.abs()).clamp(0.0, 1.0);
            if rim > 0.0 {
                let ra = rim * rim_a * (0.58 + 0.42 * (1.0 - gy));
                blend_premul(content, w, x, y, (rim_r, rim_g, rim_b), ra);
            }
        }
    }
}

fn shift_rect(r: &RECT, dy: i32) -> RECT {
    RECT {
        left: r.left,
        top: r.top - dy,
        right: r.right,
        bottom: r.bottom - dy,
    }
}

unsafe fn build_dialog_content(st: &DialogState, light_bg: bool) -> Vec<u8> {
    let w = st.dw;
    let h = st.dh;
    let mut content = vec![0u8; (w * h * 4) as usize];
    let lay = dialog_layout(st);
    let s = st.scale as f32;
    let radius = (8.0 * st.scale) as f32;

    // 上浮 2 DIP（按 DPI 缩放），平滑过渡由 hover_anim 提供
    let ok_lift = (2.0 * s * st.hover_anim[0].cur).round() as i32;
    let cancel_lift = (2.0 * s * st.hover_anim[1].cur).round() as i32;
    let ok_rect = shift_rect(&lay.ok, ok_lift);
    let cancel_rect = lay.cancel.as_ref().map(|c| shift_rect(c, cancel_lift));

    draw_glass_button(
        &mut content,
        w,
        h,
        &ok_rect,
        radius,
        s,
        st.hover_anim[0].cur,
        true,
        light_bg,
    );
    if let (Some(draw_rc), Some(_)) = (&cancel_rect, &lay.cancel) {
        draw_glass_button(
            &mut content,
            w,
            h,
            draw_rc,
            radius,
            s,
            st.hover_anim[1].cur,
            false,
            light_bg,
        );
    }

    // GDI 白色文字掩码
    let screen = GetDC(null_mut());
    let mask_dc = CreateCompatibleDC(screen);
    let mut bi = BITMAPINFOHEADER {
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
    };
    let mut mask_bits_ptr: *mut c_void = null_mut();
    let mask_bmp = CreateDIBSection(
        mask_dc,
        &mut bi,
        DIB_RGB_COLORS,
        &mut mask_bits_ptr,
        null_mut(),
        0,
    );
    let mask_old = SelectObject(mask_dc, mask_bmp);
    ReleaseDC(null_mut(), screen);
    let mask_bits = mask_bits_ptr as *mut u32;
    std::ptr::write_bytes(mask_bits as *mut u8, 0, (w * h * 4) as usize);
    SetBkMode(mask_dc, TRANSPARENT);

    let dpi = st.dpi as f32;
    let h_title = -((12.0 * dpi / 72.0).round() as i32).max(1);
    let h_body = -((9.5 * dpi / 72.0).round() as i32).max(1);
    let f_title = create_font_px("Microsoft YaHei UI", h_title, true);
    let f_body = create_font_px("Microsoft YaHei UI", h_body, false);

    let mut rc = lay.title;
    draw_text_hex(
        mask_dc,
        &st.heading,
        f_title,
        0xFFFFFF,
        &mut rc,
        DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
    );
    let mut rc = lay.msg;
    if st.lines <= 1 {
        draw_text_hex(
            mask_dc,
            &st.display_message,
            f_body,
            0xFFFFFF,
            &mut rc,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
        );
    } else {
        draw_text_hex(
            mask_dc,
            &st.display_message,
            f_body,
            0xFFFFFF,
            &mut rc,
            DT_CENTER | DT_NOPREFIX,
        );
    }
    let mut rc = ok_rect;
    draw_text_hex(
        mask_dc,
        &st.ok_label,
        f_body,
        0xFFFFFF,
        &mut rc,
        DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
    );
    if let (Some(c), Some(label)) = (&cancel_rect, &st.cancel_label) {
        let mut rc = *c;
        draw_text_hex(
            mask_dc,
            label,
            f_body,
            0xFFFFFF,
            &mut rc,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
        );
    }
    DeleteObject(f_title);
    DeleteObject(f_body);

    let title_col = if light_bg {
        accent_rgb(0x0E1A2B)
    } else {
        accent_rgb(C_ICON)
    };
    let body_col = if light_bg {
        accent_rgb(0x20314A)
    } else {
        accent_rgb(0xCFD8EC)
    };
    // 按钮文字与对应悬停光同色：确认=红，取消=蓝（亮/暗背景各取合适的明度）
    let (ok_col, cancel_col) = if light_bg {
        (accent_rgb(0xD62D3E), accent_rgb(0x1E6CD6))
    } else {
        (accent_rgb(0xFF7A82), accent_rgb(0x8FC4FF))
    };
    // 文字细阴影：白字配深色投影，深字配浅色投影，亮/暗背景都清晰
    let sh_off = (1.0 * s).round().max(1.0) as i32;
    if sh_off < h {
        for y in sh_off..h {
            for x in 0..w {
                let p = *mask_bits.add(((y - sh_off) * w + x) as usize);
                let cov = ((p >> 16) & 0xFF) as f32 / 255.0;
                if cov <= 0.0 {
                    continue;
                }
                let in_btn = in_rect(&ok_rect, x, y)
                    || cancel_rect
                        .as_ref()
                        .map_or(false, |c| in_rect(c, x, y));
                if in_btn {
                    if light_bg {
                        blend_premul(&mut content, w, x, y, (255, 255, 255), cov * 0.30);
                    } else {
                        blend_premul(&mut content, w, x, y, (6, 8, 14), cov * 0.42);
                    }
                } else if light_bg {
                    blend_premul(&mut content, w, x, y, (255, 255, 255), cov * 0.28);
                } else {
                    blend_premul(&mut content, w, x, y, (6, 8, 14), cov * 0.42);
                }
            }
        }
    }
    for y in 0..h {
        for x in 0..w {
            let p = *mask_bits.add((y * w + x) as usize);
            let cov = ((p >> 16) & 0xFF) as f32 / 255.0;
            if cov <= 0.0 {
                continue;
            }
            let rgb = if in_rect(&ok_rect, x, y) {
                ok_col
            } else if cancel_rect
                .as_ref()
                .map_or(false, |c| in_rect(c, x, y))
            {
                cancel_col
            } else if y < lay.msg.top {
                title_col
            } else {
                body_col
            };
            blend_premul(&mut content, w, x, y, rgb, cov);
        }
    }
    SelectObject(mask_dc, mask_old);
    DeleteObject(mask_bmp);
    DeleteDC(mask_dc);
    content
}

unsafe fn dialog_render_frame(hwnd: HWND, st: &mut DialogState) {
    let mut light_bg = st.glass.last_env_lum() > 0.55;
    for _ in 0..2 {
        let content = build_dialog_content(st, light_bg);
        st.glass.set_content(st.dw, st.dh, content);
        let radius = (18.0 * st.scale) as f32;
        st.glass.render_dialog(
            hwnd,
            st.x,
            st.y,
            st.dw,
            st.dh,
            radius,
            st.scale as f32,
        );
        let now_light = st.glass.last_env_lum() > 0.55;
        if now_light == light_bg {
            break;
        }
        light_bg = now_light;
    }
    st.last_bg_refresh = std::time::Instant::now();
}

fn dialog_finish(hwnd: HWND, st: &mut DialogState, val: bool) {
    if st.closed {
        return;
    }
    st.closed = true;
    st.result = val;
    unsafe {
        PostMessageW(hwnd, WM_USER_DONE, 0, 0);
    }
}

unsafe extern "system" fn dialog_wndproc(
    hwnd: HWND,
    msg: UINT,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let ptr = DIALOG.load(Ordering::Relaxed);
    if ptr.is_null() {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    let st = &mut *ptr;
    match msg {
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = zeroed();
            BeginPaint(hwnd, &mut ps);
            EndPaint(hwnd, &ps);
            0
        }
        WM_ERASEBKGND => 1,
        WM_TIMER => {
            if wparam == TIMER_DIALOG_ANIM {
                // 每帧直接轮询真实光标位置：不依赖 WM_MOUSEMOVE / 激活状态 / 鼠标捕获
                let mut pt = cursor_pos();
                ScreenToClient(hwnd, &mut pt);
                let lay = dialog_layout(st);
                let hov = if in_rect(&lay.ok, pt.x, pt.y) {
                    1
                } else if lay.cancel.as_ref().map_or(false, |c| in_rect(c, pt.x, pt.y)) {
                    2
                } else {
                    0
                };
                if hov != st.hover_btn {
                    st.hover_btn = hov;
                    st.hover_anim[0].retarget(if hov == 1 { 1.0 } else { 0.0 });
                    st.hover_anim[1].retarget(if hov == 2 { 1.0 } else { 0.0 });
                    let cur = LoadCursorW(null_mut(), if hov != 0 { IDC_HAND } else { IDC_ARROW });
                    SetCursor(cur);
                }
                // 键盘也轮询（弹窗不抢激活），且只在本进程窗口处于前台时响应，避免误触
                let fg = GetForegroundWindow();
                let ours = fg == hwnd || class_name_of(fg) == "SleepGlassMain";
                let esc_down = ours && (GetAsyncKeyState(VK_ESCAPE as i32) as u16 & 0x8000) != 0;
                let enter_down = ours && (GetAsyncKeyState(VK_RETURN as i32) as u16 & 0x8000) != 0;
                if esc_down && !st.prev_esc {
                    dialog_finish(hwnd, st, false);
                    return 0;
                }
                if enter_down && !st.prev_enter {
                    dialog_finish(hwnd, st, true);
                    return 0;
                }
                st.prev_esc = esc_down;
                st.prev_enter = enter_down;
                let mut changed = false;
                for a in st.hover_anim.iter_mut() {
                    if a.tick() {
                        changed = true;
                    }
                }
                // 悬停动画期间逐帧渲染；静止时也持续刷新背景（约 20fps），透明效果不卡旧画面
                let idle_due = st.last_bg_refresh.elapsed() >= std::time::Duration::from_millis(45);
                if changed || idle_due {
                    dialog_render_frame(hwnd, st);
                }
                if st.last_main_refresh.elapsed() >= std::time::Duration::from_millis(100) {
                    refresh_main_window();
                    st.last_main_refresh = std::time::Instant::now();
                }
            }
            0
        }
        WM_MOUSEMOVE => {
            if !st.mouse_tracking {
                st.mouse_tracking = true;
                let mut tme = TRACKMOUSEEVENT {
                    cbSize: size_of::<TRACKMOUSEEVENT>() as DWORD,
                    dwFlags: TME_LEAVE,
                    hwndTrack: hwnd,
                    dwHoverTime: 0,
                };
                TrackMouseEvent(&mut tme);
            }
            let (x, y) = lparam_xy(lparam);
            let lay = dialog_layout(st);
            let hov = if in_rect(&lay.ok, x, y) {
                1
            } else if lay.cancel.as_ref().map_or(false, |c| in_rect(c, x, y)) {
                2
            } else {
                0
            };
            if hov != st.hover_btn {
                st.hover_btn = hov;
                let a = st.hover_anim[0].retarget(if hov == 1 { 1.0 } else { 0.0 });
                let b = st.hover_anim[1].retarget(if hov == 2 { 1.0 } else { 0.0 });
                if a || b {
                    SetTimer(hwnd, TIMER_DIALOG_ANIM, 16, null());
                }
                let cur = LoadCursorW(null_mut(), if hov != 0 { IDC_HAND } else { IDC_ARROW });
                SetCursor(cur);
            }
            0
        }
        WM_MOUSELEAVE => 0,
        WM_LBUTTONDOWN => {
            let (x, y) = lparam_xy(lparam);
            let lay = dialog_layout(st);
            if in_rect(&lay.ok, x, y) {
                dialog_finish(hwnd, st, true);
            } else if lay.cancel.as_ref().map_or(false, |c| in_rect(c, x, y)) {
                dialog_finish(hwnd, st, false);
            }
            0
        }
        WM_KEYDOWN => {
            if wparam as u32 == VK_RETURN {
                dialog_finish(hwnd, st, true);
            } else if wparam as u32 == VK_ESCAPE {
                dialog_finish(hwnd, st, false);
            }
            0
        }
        WM_CLOSE => {
            dialog_finish(hwnd, st, false);
            0
        }
        WM_SETCURSOR => {
            let mut pt = cursor_pos();
            ScreenToClient(hwnd, &mut pt);
            let lay = dialog_layout(st);
            let over = in_rect(&lay.ok, pt.x, pt.y)
                || lay.cancel.as_ref().map_or(false, |c| in_rect(c, pt.x, pt.y));
            let cur = LoadCursorW(null_mut(), if over { IDC_HAND } else { IDC_ARROW });
            SetCursor(cur);
            1
        }
        WM_USER_DONE => 0,
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

unsafe fn create_font_px(face: &str, height: i32, bold: bool) -> HFONT {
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

fn show_glass_dialog(
    heading: &str,
    message: &str,
    ok_label: &str,
    cancel_label: Option<&str>,
    scale: f64,
    dpi: u32,
) -> bool {
    unsafe {
        let width_dip = if cancel_label.is_some() { 340.0 } else { 380.0 };
        let (display_message, lines) = wrap_dialog_message(message, width_dip);
        let height_dip = 150.0 + lines as f64 * 22.0;
        let dw = px(width_dip, scale);
        let dh = px(height_dip, scale);
        let (mon, _) = monitor_rect_from_point(0, 0);
        let x = mon.left + (mon.width() - dw) / 2;
        let y = mon.top + (mon.height() - dh) / 2;

        let hinst = GetModuleHandleW(null());
        let cls = wide("SleepGlassDialog");
        let wc = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as UINT,
            style: 0,
            lpfnWndProc: Some(dialog_wndproc),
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

        let mut st = Box::new(DialogState {
            heading: heading.to_string(),
            display_message,
            lines,
            ok_label: ok_label.to_string(),
            cancel_label: cancel_label.map(|s| s.to_string()),
            hover_btn: 0,
            hover_anim: [HoverAnim::new(), HoverAnim::new()],
            mouse_tracking: false,
            prev_enter: (GetAsyncKeyState(VK_RETURN as i32) as u16 & 0x8000) != 0,
            prev_esc: (GetAsyncKeyState(VK_ESCAPE as i32) as u16 & 0x8000) != 0,
            last_bg_refresh: std::time::Instant::now(),
            last_main_refresh: std::time::Instant::now(),
            result: false,
            closed: false,
            dw,
            dh,
            x,
            y,
            scale,
            dpi,
            glass: GlassRenderer::new(),
        });
        let ptr: *mut DialogState = &mut *st;
        DIALOG.store(ptr, Ordering::Relaxed);
        let ttl = wide(heading);
        let hwnd = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            cls.as_ptr(),
            ttl.as_ptr(),
            WS_POPUP,
            x,
            y,
            dw,
            dh,
            null_mut(),
            null_mut(),
            hinst,
            null_mut(),
        );
        if hwnd.is_null() {
            DIALOG.store(null_mut(), Ordering::Relaxed);
            return false;
        }
        disable_dwm_frame(hwnd);
        dialog_render_frame(hwnd, &mut *ptr);
        ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        SetTimer(hwnd, TIMER_DIALOG_ANIM, 15, null());

        MODAL_OPEN.store(true, Ordering::Relaxed);
        let mut msg: MSG = zeroed();
        loop {
            let r = GetMessageW(&mut msg, null_mut(), 0, 0);
            if r <= 0 {
                break;
            }
            if msg.message == WM_USER_DONE && msg.hwnd == hwnd {
                break;
            }
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        MODAL_OPEN.store(false, Ordering::Relaxed);
        let res = (*ptr).result;
        KillTimer(hwnd, TIMER_DIALOG_ANIM);
        DestroyWindow(hwnd);
        DIALOG.store(null_mut(), Ordering::Relaxed);
        drop(st);
        res
    }
}

fn confirm_mode_reboot(mode_name: &str, scale: f64, dpi: u32) -> bool {
    let heading = format!("切换到{}并重启？", mode_name);
    show_glass_dialog(
        &heading,
        "点击确认后系统会立即重启，未保存的工作请先保存。",
        "确认重启",
        Some("取消"),
        scale,
        dpi,
    )
}

// ---------- 动作：休眠 / 关屏 / 显卡模式重启 ----------
fn invoke_sleep(scale: f64, dpi: u32, risk_popup: bool) {
    log("用户点击了休眠按钮");
    if risk_popup
        && !show_glass_dialog(
            "进入休眠？",
            "点击确认后电脑会立即进入休眠。",
            "确认休眠",
            Some("取消"),
            scale,
            dpi,
        )
    {
        log("用户取消了休眠");
        return;
    }
    let mut cmd = Command::new("rundll32.exe");
    cmd.raw_arg("powrprof.dll,SetSuspendState Hibernate");
    cmd.creation_flags(CREATE_NO_WINDOW);
    match cmd.spawn() {
        Ok(_) => log("休眠命令已调用"),
        Err(e) => {
            log(&format!("休眠失败: {}", e));
            show_tip(&format!("休眠操作失败:\n\n{}", e), "错误", scale, dpi);
        }
    }
}

fn video_idle_state_path() -> PathBuf {
    std::env::temp_dir().join("SleepScreenTool.videoidle.bak")
}

fn get_video_idle_value() -> Option<(i32, i32)> {
    let mut cmd = Command::new("powercfg.exe");
    cmd.args(["/query", "SCHEME_CURRENT", "SUB_VIDEO", "VIDEOIDLE"]);
    cmd.creation_flags(CREATE_NO_WINDOW);
    let out = cmd.output().ok()?;
    let text = String::from_utf8_lossy(&out.stdout);
    let mut vals: Vec<i32> = Vec::new();
    for line in text.lines() {
        if let Some(pos) = line.find("0x") {
            let hexpart: String = line[pos + 2..]
                .chars()
                .take_while(|c| c.is_ascii_hexdigit())
                .collect();
            if !hexpart.is_empty() {
                if let Ok(v) = i32::from_str_radix(&hexpart, 16) {
                    vals.push(v);
                }
            }
        }
    }
    if vals.len() < 2 {
        return None;
    }
    Some((vals[vals.len() - 2], vals[vals.len() - 1]))
}

fn set_video_idle_value(ac: i32, dc: i32) {
    let acs = ac.to_string();
    let dcs = dc.to_string();
    let cmds: [(&str, Vec<String>); 3] = [
        (
            "/setacvalueindex",
            vec![
                "SCHEME_CURRENT".to_string(),
                "SUB_VIDEO".to_string(),
                "VIDEOIDLE".to_string(),
                acs,
            ],
        ),
        (
            "/setdcvalueindex",
            vec![
                "SCHEME_CURRENT".to_string(),
                "SUB_VIDEO".to_string(),
                "VIDEOIDLE".to_string(),
                dcs,
            ],
        ),
        (
            "/setactive",
            vec!["SCHEME_CURRENT".to_string()],
        ),
    ];
    for (flag, args) in cmds.iter() {
        let mut cmd = Command::new("powercfg.exe");
        cmd.arg(flag);
        for a in args {
            cmd.arg(a);
        }
        cmd.creation_flags(CREATE_NO_WINDOW);
        cmd.stdout(Stdio::null()).stderr(Stdio::null());
        let _ = cmd.status();
    }
}

fn invoke_screen_off(_scale: f64, _dpi: u32) {
    log("用户点击了关屏按钮");
    let orig = match get_video_idle_value() {
        Some(v) => v,
        None => {
            log("读取显示器超时失败，未执行关屏");
            return;
        }
    };
    std::thread::spawn(move || unsafe {
        // 关屏期间保持系统处于工作状态，避免 Modern Standby 把亮屏超时当成进入休眠
        SetThreadExecutionState(ES_CONTINUOUS | ES_SYSTEM_REQUIRED | ES_AWAYMODE_REQUIRED);
        let state_path = video_idle_state_path();
        let _ = fs::write(&state_path, format!("{},{}", orig.0, orig.1));
        set_video_idle_value(1, 1);
        log(&format!(
            "显示器超时临时设为 1 秒（原 交流={} 直流={}），系统保持唤醒",
            orig.0, orig.1
        ));
        let start = std::time::Instant::now();
        let mut blanked = false;
        while start.elapsed().as_secs_f64() < 8.0 {
            std::thread::sleep(std::time::Duration::from_millis(150));
            if idle_milliseconds() >= 1200 {
                blanked = true;
                break;
            }
        }
        if blanked {
            std::thread::sleep(std::time::Duration::from_millis(800));
            log("显示器已熄灭（仅关屏，系统保持唤醒）");
        } else {
            log("等待熄屏超时（期间持续有输入），直接还原");
        }
        set_video_idle_value(orig.0, orig.1);
        let check = get_video_idle_value();
        match check {
            Some((a, d)) => log(&format!(
                "显示器超时已还原 交流={} 直流={}；回读 {}/{}",
                orig.0, orig.1, a, d
            )),
            None => log(&format!(
                "显示器超时已还原 交流={} 直流={}；回读 N/A",
                orig.0, orig.1
            )),
        }
        let _ = fs::remove_file(&state_path);
        if blanked {
            // 保持系统不休眠，直到检测到输入（用户唤醒屏幕）
            loop {
                std::thread::sleep(std::time::Duration::from_millis(150));
                if idle_milliseconds() < 1000 {
                    log("检测到输入，关屏保持结束");
                    break;
                }
            }
        }
        SetThreadExecutionState(ES_CONTINUOUS);
    });
}

#[derive(Clone, Default)]
struct GpuModePlan {
    action: String,
    reason: String,
    channel: String,
}

#[derive(Clone, Default)]
struct GpuPlans {
    current: String,
    igpu: GpuModePlan,
    dgpu: GpuModePlan,
}

static GPU_PLAN_CACHE: Mutex<Option<(std::time::Instant, GpuPlans)>> = Mutex::new(None);
static GPU_PLAN_RUN_LOCK: Mutex<()> = Mutex::new(());

fn parse_gpu_plan(script: &PathBuf) -> GpuPlans {
    let plan_file = std::env::temp_dir().join("SleepScreenTool.gpu.plan");
    let text = match fs::read_to_string(&plan_file) {
        Ok(t) => t,
        Err(_) => {
            return GpuPlans {
                current: "unknown".to_string(),
                igpu: GpuModePlan {
                    action: "unsupported".to_string(),
                    reason: "显卡模式检测失败".to_string(),
                    channel: String::new(),
                },
                dgpu: GpuModePlan {
                    action: "unsupported".to_string(),
                    reason: "显卡模式检测失败".to_string(),
                    channel: String::new(),
                },
            }
        }
    };
    let mut plans = GpuPlans::default();
    for line in text.lines() {
        if let Some((k, v)) = line.split_once('=') {
            let k = k.trim();
            let v = v.trim().to_string();
            match k {
                "current" => plans.current = v,
                "igpu" => plans.igpu.action = v,
                "dgpu" => plans.dgpu.action = v,
                "reason_igpu" => plans.igpu.reason = v,
                "reason_dgpu" => plans.dgpu.reason = v,
                "channel_igpu" => plans.igpu.channel = v,
                "channel_dgpu" => plans.dgpu.channel = v,
                _ => {}
            }
        }
    }
    let _ = script;
    plans
}

fn run_gpu_plan_locked(script: &PathBuf) -> GpuPlans {
    let plan_file = std::env::temp_dir().join("SleepScreenTool.gpu.plan");
    let _ = fs::remove_file(&plan_file);
    let mut cmd = Command::new("powershell.exe");
    cmd.args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"]);
    cmd.arg(script);
    cmd.args(["-Mode", "plan"]);
    cmd.creation_flags(CREATE_NO_WINDOW);
    cmd.stdout(Stdio::null()).stderr(Stdio::null());
    let _ = cmd.status();
    parse_gpu_plan(script)
}

fn refresh_gpu_plans_async(script: PathBuf) {
    std::thread::spawn(move || {
        let _run = match GPU_PLAN_RUN_LOCK.lock() {
            Ok(g) => g,
            Err(e) => e.into_inner(),
        };
        let plans = run_gpu_plan_locked(&script);
        if let Ok(mut g) = GPU_PLAN_CACHE.lock() {
            *g = Some((std::time::Instant::now(), plans));
        }
    });
}

fn get_gpu_plans(script: &PathBuf) -> GpuPlans {
    if let Ok(g) = GPU_PLAN_CACHE.lock() {
        if let Some((t, p)) = g.as_ref() {
            if t.elapsed().as_secs() < 300 {
                return p.clone();
            }
        }
    }
    let _run = match GPU_PLAN_RUN_LOCK.lock() {
        Ok(g) => g,
        Err(e) => e.into_inner(),
    };
    if let Ok(g) = GPU_PLAN_CACHE.lock() {
        if let Some((t, p)) = g.as_ref() {
            if t.elapsed().as_secs() < 300 {
                return p.clone();
            }
        }
    }
    let plans = run_gpu_plan_locked(script);
    if let Ok(mut g) = GPU_PLAN_CACHE.lock() {
        *g = Some((std::time::Instant::now(), plans.clone()));
    }
    plans
}

fn invalidate_gpu_plans(script: &PathBuf) {
    if let Ok(mut g) = GPU_PLAN_CACHE.lock() {
        *g = None;
    }
    refresh_gpu_plans_async(script.clone());
}

fn invoke_gpu_mode_reboot(mode: &str, scale: f64, dpi: u32, risk_popup: bool) {
    let mode_name = if mode == "igpu" { "核显模式" } else { "独显直连" };
    log(&format!("用户点击了 {} 切换按钮", mode_name));
    let script = gpu_script_path();
    if !script.exists() {
        log("未找到 显卡模式切换.ps1");
        show_tip(
            "未找到 显卡模式切换.ps1，请确保它和本程序放在同一文件夹。",
            "玻璃小组件",
            scale,
            dpi,
        );
        return;
    }
    let plans = get_gpu_plans(&script);
    let plan = if mode == "igpu" { &plans.igpu } else { &plans.dgpu };
    match plan.action.as_str() {
        "same" => {
            log(&format!("当前已是{}，无需切换", mode_name));
            show_tip(
                &format!("当前已经是{}，无需切换。", mode_name),
                "玻璃小组件",
                scale,
                dpi,
            );
            return;
        }
        "unsupported" => {
            let why = if plan.reason.is_empty() {
                "未检测到可用的切换通道"
            } else {
                plan.reason.as_str()
            };
            log(&format!("不支持切换到{}: {}", mode_name, why));
            show_tip(
                &format!("当前设备无法切换到{}：\n{}", mode_name, why),
                "玻璃小组件",
                scale,
                dpi,
            );
            return;
        }
        "hot" | "reboot" => {}
        _ => {
            log("显卡模式切换方式未知，已取消");
            show_tip("无法检测显卡切换方式，已取消。", "玻璃小组件", scale, dpi);
            return;
        }
    }
    let is_hot = plan.action == "hot";
    if let Ok(mut g) = GPU_PLAN_CACHE.lock() {
        // 保持缓存
        let _ = g.as_ref();
    }
    if risk_popup {
        let ok_label = if is_hot { "确认切换" } else { "确认重启" };
        let msg = if is_hot {
            "点击确认后将直接切换显卡模式，无需重启。"
        } else {
            "点击确认后系统会立即重启，未保存的工作请先保存。"
        };
        let heading = format!("切换到{}？", mode_name);
        if !show_glass_dialog(&heading, msg, ok_label, Some("取消"), scale, dpi) {
            log(if is_hot { "用户取消了切换" } else { "用户取消了重启" });
            return;
        }
    }
    if !unsafe { ensure_gpu_task(scale, dpi) } {
        log("显卡切换任务未就绪，已取消");
        return;
    }
    let req_mode = if is_hot {
        format!("hot_{}", mode)
    } else {
        mode.to_string()
    };
    let req_file = std::env::temp_dir().join("SleepScreenTool.gpumode");
    let res_file = std::env::temp_dir().join("SleepScreenTool.gpu.result");
    let _ = fs::remove_file(&res_file);
    if let Err(e) = fs::write(&req_file, req_mode.as_bytes()) {
        log(&format!("切换显卡模式失败: {}", e));
        show_tip(
            &format!("切换显卡模式失败:\n\n{}", e),
            "玻璃小组件",
            scale,
            dpi,
        );
        return;
    }
    log(&format!(
        "已写入显卡模式请求: {} ({})",
        req_mode,
        if is_hot { "热切换" } else { "重启切换" }
    ));
    let mut cmd = Command::new("schtasks.exe");
    cmd.args(["/run", "/tn", "SleepScreenTool-GpuMode"]);
    cmd.creation_flags(CREATE_NO_WINDOW);
    match cmd.output() {
        Ok(out) if out.status.success() => {
            log("已触发计划任务 SleepScreenTool-GpuMode");
        }
        Ok(out) => {
            let mut s = String::from_utf8_lossy(&out.stdout).to_string();
            s.push(' ');
            s.push_str(&String::from_utf8_lossy(&out.stderr));
            let s = s.trim().to_string();
            log(&format!("切换显卡模式失败: {}", s));
            show_tip(
                &format!("切换显卡模式失败:\n\n{}", s),
                "玻璃小组件",
                scale,
                dpi,
            );
            return;
        }
        Err(e) => {
            log(&format!("切换显卡模式失败: {}", e));
            show_tip(
                &format!("切换显卡模式失败:\n\n{}", e),
                "玻璃小组件",
                scale,
                dpi,
            );
            return;
        }
    }

    // 等待切换脚本结果
    let timeout = if is_hot {
        std::time::Duration::from_secs(35)
    } else {
        std::time::Duration::from_secs(10)
    };
    let start = std::time::Instant::now();
    loop {
        if let Ok(text) = fs::read_to_string(&res_file) {
            let t = text.trim();
            if let Some(rest) = t.strip_prefix("ok:") {
                log(&format!("显卡模式切换完成: ok:{}", rest));
                if is_hot {
                    invalidate_gpu_plans(&script);
                    if rest == "same" {
                        show_tip(
                            &format!("当前已经是{}，无需切换。", mode_name),
                            "玻璃小组件",
                            scale,
                            dpi,
                        );
                    } else {
                        show_tip(
                            &format!("已切换到{}（无需重启）。", mode_name),
                            "玻璃小组件",
                            scale,
                            dpi,
                        );
                    }
                }
                return;
            } else if let Some(rest) = t.strip_prefix("err:") {
                log(&format!("显卡模式切换失败: {}", rest));
                if is_hot {
                    invalidate_gpu_plans(&script);
                }
                show_tip(
                    &format!("切换到{}失败：\n{}", mode_name, rest),
                    "玻璃小组件",
                    scale,
                    dpi,
                );
                return;
            }
        }
        if start.elapsed() >= timeout {
            log("等待显卡模式切换结果超时");
            if is_hot {
                invalidate_gpu_plans(&script);
                show_tip(
                    &format!("切换到{}超时，请检查当前显卡模式。", mode_name),
                    "玻璃小组件",
                    scale,
                    dpi,
                );
            }
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(200));
    }
}

// ---------- 通用路径：显卡任务自动定位 / 开机自启 ----------
fn gpu_script_path() -> PathBuf {
    exe_dir().join("显卡模式切换.ps1")
}

fn gpu_task_points_to(script: &PathBuf) -> bool {
    // 用 .Contains 判断任务参数里是否包含当前脚本路径（输出纯 ASCII 避免编码问题）
    let escaped = script.to_string_lossy().replace('\'', "''");
    let ps = format!(
        "$ErrorActionPreference='SilentlyContinue';$t=Get-ScheduledTask -TaskName 'SleepScreenTool-GpuMode';if($t -and ((($t.Actions | ForEach-Object {{ $_.Arguments }}) -join ' ').Contains('{}'))){{'OK'}}else{{'NO'}}",
        escaped
    );
    let mut cmd = Command::new("powershell.exe");
    cmd.args(["-NoProfile", "-Command", &ps]);
    cmd.creation_flags(CREATE_NO_WINDOW);
    match cmd.output() {
        Ok(out) => String::from_utf8_lossy(&out.stdout).trim() == "OK",
        Err(_) => false,
    }
}

unsafe fn ensure_gpu_task(scale: f64, dpi: u32) -> bool {
    let script = gpu_script_path();
    if !script.exists() {
        log("未找到 显卡模式切换.ps1");
        show_tip(
            "未找到 显卡模式切换.ps1，请确保它和本程序放在同一文件夹。",
            "玻璃小组件",
            scale,
            dpi,
        );
        return false;
    }
    if gpu_task_points_to(&script) {
        return true;
    }
    log("显卡切换任务缺失或路径不匹配，请求管理员更新");
    let setup_path = std::env::temp_dir().join("SleepScreenTool.setup-task.ps1");
    let escaped = script.to_string_lossy().replace('\'', "''");
    let content = format!(
        "$ErrorActionPreference = 'Stop'\r\n$script = '{escaped}'\r\n$action = New-ScheduledTaskAction -Execute 'powershell.exe' -Argument ('-NoProfile -ExecutionPolicy Bypass -WindowStyle Hidden -File \"' + $script + '\"')\r\n$principal = New-ScheduledTaskPrincipal -UserId $env:USERNAME -LogonType Interactive -RunLevel Highest\r\n$settings = New-ScheduledTaskSettingsSet -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries -ExecutionTimeLimit (New-TimeSpan -Minutes 10)\r\nRegister-ScheduledTask -TaskName 'SleepScreenTool-GpuMode' -Action $action -Principal $principal -Settings $settings -Force | Out-Null\r\n",
        escaped = escaped
    );
    let mut bytes = vec![0xEFu8, 0xBB, 0xBF];
    bytes.extend_from_slice(content.as_bytes());
    if fs::write(&setup_path, bytes).is_err() {
        log("写入任务安装脚本失败");
        return false;
    }
    let params = format!(
        "-NoProfile -ExecutionPolicy Bypass -WindowStyle Hidden -File \"{}\"",
        setup_path.display()
    );
    let ret = ShellExecuteW(
        null_mut(),
        wide("runas").as_ptr(),
        wide("powershell.exe").as_ptr(),
        wide(&params).as_ptr(),
        null(),
        1, // SW_SHOWNORMAL
    );
    let launched = (ret as isize) > 32;
    if !launched {
        log("管理员权限被拒绝，显卡切换任务未更新");
        let _ = fs::remove_file(&setup_path);
        show_tip(
            "需要管理员权限来安装/更新显卡切换任务，本次已取消。",
            "玻璃小组件",
            scale,
            dpi,
        );
        return false;
    }
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(15);
    let mut ok = false;
    while std::time::Instant::now() < deadline {
        std::thread::sleep(std::time::Duration::from_millis(400));
        if gpu_task_points_to(&script) {
            ok = true;
            break;
        }
    }
    let _ = fs::remove_file(&setup_path);
    if !ok {
        log("显卡切换任务更新超时");
        show_tip(
            "显卡切换任务安装未完成，请稍后重试或以管理员身份运行。",
            "玻璃小组件",
            scale,
            dpi,
        );
        return false;
    }
    log("显卡切换任务已绑定到当前目录的 显卡模式切换.ps1");
    true
}

unsafe fn set_autostart(enabled: bool) {
    let subkey = wide("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
    let hkcu: *mut c_void = 0xFFFF_FFFF_8000_0001usize as *mut c_void;
    let mut hkey: *mut c_void = null_mut();
    let rc = RegCreateKeyExW(
        hkcu,
        subkey.as_ptr(),
        0,
        null_mut(),
        0,
        0x0002, // KEY_SET_VALUE
        null_mut(),
        &mut hkey,
        null_mut(),
    );
    if rc == 0 && !hkey.is_null() {
        let old_name = wide("悬浮窗小工具");
        let _ = RegDeleteValueW(hkey, old_name.as_ptr());
        let name = wide("玻璃小组件");
        if enabled {
            if let Ok(exe) = std::env::current_exe() {
                let value = format!("{}{}{}", '"', exe.to_string_lossy(), '"');
                let wv = wide(&value);
                let _ = RegSetValueExW(
                    hkey,
                    name.as_ptr(),
                    0,
                    1, // REG_SZ
                    wv.as_ptr() as *const u8,
                    (wv.len() * 2) as DWORD,
                );
            }
        } else {
            let _ = RegDeleteValueW(hkey, name.as_ptr());
        }
        let old1 = wide("SleepScreenTool");
        let _ = RegDeleteValueW(hkey, old1.as_ptr());
        let old2 = wide("SleepScreenTool-HideWatcher");
        let _ = RegDeleteValueW(hkey, old2.as_ptr());
        RegCloseKey(hkey);
        log(if enabled { "开机自启已开启" } else { "开机自启已关闭" });
    } else {
        log(&format!("开机自启设置失败 rc={}", rc));
    }
}


// ---------- 首次使用引导（漫画文本框） ----------
const G_DT_WORDBREAK: UINT = 0x0010;

#[derive(Clone, Copy, PartialEq)]
enum GuideTail {
    Up,
    Right,
}

struct GuideState {
    step: usize,
    title: String,
    body: String,
    btn_label: String,
    tail: GuideTail,
    w_dip: f32,
    h_dip: f32,
    scale: f32,
    dpi: u32,
    accent: u32,
    hover_btn: bool,
    win_x: i32,
    win_y: i32,
}

static GUIDE: AtomicPtr<GuideState> = AtomicPtr::new(null_mut());
static GUIDE_SKIP: AtomicBool = AtomicBool::new(false);
const GUIDE_TOTAL: usize = 4;

fn guide_px(v: f32, s: f32) -> i32 {
    (v * s).round() as i32
}

unsafe fn guide_round_rect(
    hdc: HDC,
    l: i32,
    t: i32,
    r: i32,
    b: i32,
    rad: i32,
    fill_hex: u32,
    border: Option<(u32, i32)>,
) {
    let brush = CreateSolidBrush(colorref(fill_hex));
    let (pen, owned) = match border {
        Some((hex, w)) => (CreatePen(0, w, colorref(hex)), true),
        None => (GetStockObject(5), false),
    };
    let ob = SelectObject(hdc, brush);
    let op = SelectObject(hdc, pen);
    RoundRect(hdc, l, t, r, b, rad, rad);
    SelectObject(hdc, ob);
    SelectObject(hdc, op);
    DeleteObject(brush);
    if owned {
        DeleteObject(pen);
    }
}

fn guide_layout(st: &GuideState) -> (i32, i32, i32, i32, i32) {
    let s = st.scale;
    let w = guide_px(st.w_dip, s);
    let h = guide_px(st.h_dip, s);
    let tail = guide_px(18.0, s);
    let (cw, ch, ox, oy) = match st.tail {
        GuideTail::Up => (w, h + tail, 0, tail),
        GuideTail::Right => (w + tail, h, 0, 0),
    };
    (cw, ch, ox, oy, tail)
}

fn guide_button_rect(st: &GuideState) -> RECT {
    let s = st.scale;
    let w = st.w_dip;
    let h = st.h_dip;
    RECT {
        left: guide_px(w - 24.0 - 124.0, s),
        top: guide_px(h - 22.0 - 40.0, s),
        right: guide_px(w - 24.0, s),
        bottom: guide_px(h - 22.0, s),
    }
}

fn guide_hit_button(st: &GuideState, mx: i32, my: i32) -> bool {
    let (_, _, ox, oy, _) = guide_layout(st);
    let br = guide_button_rect(st);
    let x = mx - ox;
    let y = my - oy;
    x >= br.left && x <= br.right && y >= br.top && y <= br.bottom
}

unsafe fn guide_paint(hdc: HDC, st: &GuideState) {
    let s = st.scale;
    let dpi = st.dpi;
    let (cw, ch, ox, oy, tail) = guide_layout(st);
    let ink = 0x1E22_30;
    let paper = 0xFFFD_F4;
    let w = guide_px(st.w_dip, s);
    let h = guide_px(st.h_dip, s);

    // 背景（与面板一致的奶白）
    let bg = CreateSolidBrush(colorref(paper));
    let full = RECT {
        left: 0,
        top: 0,
        right: cw,
        bottom: ch,
    };
    FillRect(hdc, &full, bg);
    DeleteObject(bg);

    // 气泡尾巴（先画，面板盖住底边）
    let (pts, _, _, _, _, _) = guide_tail_points(st);
    let _ = (w, h, tail);
    let tb = CreateSolidBrush(colorref(paper));
    let tp = CreatePen(0, guide_px(3.0, s), colorref(ink));
    let ob = SelectObject(hdc, tb);
    let op = SelectObject(hdc, tp);
    Polygon(hdc, pts.as_ptr(), 3);
    SelectObject(hdc, ob);
    SelectObject(hdc, op);
    DeleteObject(tb);
    DeleteObject(tp);

    // 漫画面板
    guide_round_rect(
        hdc,
        ox,
        oy,
        ox + w,
        oy + h,
        guide_px(18.0, s),
        paper,
        Some((ink, guide_px(3.0, s))),
    );

    // 步骤徽章
    let badge = format!("{} / {}", st.step, GUIDE_TOTAL);
    guide_round_rect(
        hdc,
        ox + guide_px(24.0, s),
        oy + guide_px(18.0, s),
        ox + guide_px(24.0 + 84.0, s),
        oy + guide_px(18.0 + 30.0, s),
        guide_px(15.0, s),
        st.accent,
        Some((ink, guide_px(2.0, s))),
    );
    let f_badge = create_font_px(
        "Microsoft YaHei UI",
        -((10.0 * dpi as f32 / 72.0).round() as i32).max(1),
        true,
    );
    let mut rc = RECT {
        left: ox + guide_px(24.0, s),
        top: oy + guide_px(18.0, s),
        right: ox + guide_px(108.0, s),
        bottom: oy + guide_px(48.0, s) + guide_px(1.0, s),
    };
    draw_text_hex(
        hdc,
        &badge,
        f_badge,
        0xFFFFFF,
        &mut rc,
        DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
    );
    DeleteObject(f_badge);

    // 标题
    let f_title = create_font_px(
        "Microsoft YaHei UI",
        -((15.0 * dpi as f32 / 72.0).round() as i32).max(1),
        true,
    );
    let mut rc = RECT {
        left: ox + guide_px(116.0, s),
        top: oy + guide_px(12.0, s),
        right: ox + w - guide_px(22.0, s),
        bottom: oy + guide_px(48.0, s),
    };
    draw_text_hex(
        hdc,
        &st.title,
        f_title,
        ink,
        &mut rc,
        DT_LEFT_ALIGN | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
    );
    DeleteObject(f_title);

    // 正文
    let f_body = create_font_px(
        "Microsoft YaHei UI",
        -((10.5 * dpi as f32 / 72.0).round() as i32).max(1),
        false,
    );
    let mut rc = RECT {
        left: ox + guide_px(26.0, s),
        top: oy + guide_px(60.0, s),
        right: ox + w - guide_px(26.0, s),
        bottom: oy + h - guide_px(76.0, s),
    };
    draw_text_hex(
        hdc,
        &st.body,
        f_body,
        0x2A3040,
        &mut rc,
        DT_WORDBREAK_LOCAL | G_DT_WORDBREAK | DT_NOPREFIX,
    );
    DeleteObject(f_body);

    // 下一步按钮
    let br = guide_button_rect(st);
    let bx1 = ox + br.left;
    let by1 = oy + br.top;
    let bx2 = ox + br.right;
    let by2 = oy + br.bottom;
    guide_round_rect(
        hdc,
        bx1 + guide_px(4.0, s),
        by1 + guide_px(4.0, s),
        bx2 + guide_px(4.0, s),
        by2 + guide_px(4.0, s),
        guide_px(14.0, s),
        ink,
        None,
    );
    guide_round_rect(
        hdc,
        bx1,
        by1,
        bx2,
        by2,
        guide_px(14.0, s),
        if st.hover_btn { 0x5C8CFF } else { st.accent },
        Some((ink, guide_px(2.0, s))),
    );
    let f_btn = create_font_px(
        "Microsoft YaHei UI",
        -((11.0 * dpi as f32 / 72.0).round() as i32).max(1),
        true,
    );
    let mut rc = RECT {
        left: bx1,
        top: by1,
        right: bx2,
        bottom: by2,
    };
    draw_text_hex(
        hdc,
        &st.btn_label,
        f_btn,
        0xFFFFFF,
        &mut rc,
        DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
    );
    DeleteObject(f_btn);
}


fn guide_rrect_cov(px: f32, py: f32, l: f32, t: f32, r: f32, b: f32, rad: f32) -> f32 {
    let cx = (l + r) * 0.5;
    let cy = (t + b) * 0.5;
    let hw = ((r - l) * 0.5).max(0.0);
    let hh = ((b - t) * 0.5).max(0.0);
    let rr = rad.min(hw).min(hh).max(0.0);
    let qx = (px - cx).abs() - (hw - rr);
    let qy = (py - cy).abs() - (hh - rr);
    let ox = qx.max(0.0);
    let oy = qy.max(0.0);
    let d = (ox * ox + oy * oy).sqrt() + qx.max(qy).min(0.0) - rr;
    (0.5 - d).clamp(0.0, 1.0)
}

fn guide_point_in_tri(px: f32, py: f32, tri: &[POINT; 3]) -> bool {
    let ax = tri[0].x as f32;
    let ay = tri[0].y as f32;
    let bx = tri[1].x as f32;
    let by = tri[1].y as f32;
    let cx = tri[2].x as f32;
    let cy = tri[2].y as f32;
    let d1 = (px - bx) * (ay - by) - (ax - bx) * (py - by);
    let d2 = (px - cx) * (by - cy) - (bx - cx) * (py - cy);
    let d3 = (px - ax) * (cy - ay) - (cx - ax) * (py - ay);
    let neg = d1 < 0.0 || d2 < 0.0 || d3 < 0.0;
    let pos = d1 > 0.0 || d2 > 0.0 || d3 > 0.0;
    !(neg && pos)
}

fn guide_tail_cov(px: f32, py: f32, tri: &[POINT; 3]) -> f32 {
    let mut hits = 0;
    for sy in 0..2 {
        for sx in 0..2 {
            let x = px + (sx as f32 - 0.5) * 0.5 + 0.25;
            let y = py + (sy as f32 - 0.5) * 0.5 + 0.25;
            if guide_point_in_tri(x, y, tri) {
                hits += 1;
            }
        }
    }
    hits as f32 / 4.0
}

unsafe fn guide_tail_points(st: &GuideState) -> ([POINT; 3], i32, i32, i32, i32, i32) {
    let s = st.scale;
    let (cw, ch, ox, oy, tail) = guide_layout(st);
    let w = guide_px(st.w_dip, s);
    let h = guide_px(st.h_dip, s);
    let pts = match st.tail {
        GuideTail::Up => [
            POINT {
                x: ox + w / 2 - guide_px(28.0, s),
                y: oy + guide_px(4.0, s),
            },
            POINT {
                x: ox + w / 2 + guide_px(8.0, s),
                y: oy + guide_px(4.0, s),
            },
            POINT {
                x: ox + w / 2 - guide_px(8.0, s),
                y: 2,
            },
        ],
        GuideTail::Right => [
            POINT {
                x: ox + w - guide_px(4.0, s),
                y: oy + h / 2 - guide_px(24.0, s),
            },
            POINT {
                x: ox + w - guide_px(4.0, s),
                y: oy + h / 2 + guide_px(20.0, s),
            },
            POINT {
                x: ox + w + tail - 2,
                y: oy + h / 2 - guide_px(8.0, s),
            },
        ],
    };
    (pts, cw, ch, ox, oy, tail)
}

unsafe fn guide_render(hwnd: HWND, st: &GuideState) {
    let (pts, cw, ch, ox, oy, _tail) = guide_tail_points(st);
    let screen = GetDC(null_mut());
    let mem = CreateCompatibleDC(screen);
    ReleaseDC(null_mut(), screen);
    let mut bi = BITMAPINFOHEADER {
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
    };
    let mut bits_ptr: *mut c_void = null_mut();
    let bmp = CreateDIBSection(mem, &bi, DIB_RGB_COLORS, &mut bits_ptr, null_mut(), 0);
    let old = SelectObject(mem, bmp);
    guide_paint(mem, st);

    // 按圆角面板 + 尾巴裁剪 alpha，窗口外完全透明
    let s = st.scale;
    let w = guide_px(st.w_dip, s);
    let h = guide_px(st.h_dip, s);
    let rad = guide_px(18.0, s) as f32;
    let l = ox as f32;
    let t = oy as f32;
    let r = (ox + w) as f32;
    let b = (oy + h) as f32;
    let bits = bits_ptr as *mut u8;
    let n = (cw * ch) as usize;
    // 先对半透明边缘做预乘；裁剪需要逐像素覆盖度
    let mut coverage = vec![0.0f32; n];
    for y in 0..ch {
        let py = y as f32 + 0.5;
        for x in 0..cw {
            let px = x as f32 + 0.5;
            let rc = guide_rrect_cov(px, py, l, t, r, b, rad);
            let tc = guide_tail_cov(px, py, &pts);
            let cov = rc.max(tc);
            coverage[(y * cw + x) as usize] = cov;
        }
    }
    for i in 0..n {
        let cov = coverage[i];
        let p = i * 4;
        if cov <= 0.0 {
            *bits.add(p) = 0;
            *bits.add(p + 1) = 0;
            *bits.add(p + 2) = 0;
            *bits.add(p + 3) = 0;
        } else {
            let b0 = (*bits.add(p) as f32 * cov).round() as u8;
            let g0 = (*bits.add(p + 1) as f32 * cov).round() as u8;
            let r0 = (*bits.add(p + 2) as f32 * cov).round() as u8;
            *bits.add(p) = b0;
            *bits.add(p + 1) = g0;
            *bits.add(p + 2) = r0;
            *bits.add(p + 3) = (cov * 255.0).round() as u8;
        }
    }
    let pt_dst = POINT { x: st.win_x, y: st.win_y };
    let size = SIZE { cx: cw, cy: ch };
    let pt_src = POINT { x: 0, y: 0 };
    let blend = BLENDFUNCTION {
        BlendOp: AC_SRC_OVER,
        BlendFlags: 0,
        SourceConstantAlpha: 255,
        AlphaFormat: AC_SRC_ALPHA,
    };
    UpdateLayeredWindow(
        hwnd,
        null_mut(),
        &pt_dst,
        &size,
        mem,
        &pt_src,
        0,
        &blend,
        ULW_ALPHA,
    );
    SelectObject(mem, old);
    DeleteObject(bmp);
    DeleteDC(mem);
}

const DT_LEFT_ALIGN: UINT = 0x0000;
const DT_WORDBREAK_LOCAL: UINT = 0x0010;

unsafe extern "system" fn guide_wndproc(
    hwnd: HWND,
    msg: UINT,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let ptr = GUIDE.load(Ordering::Relaxed);
    if ptr.is_null() {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    let st = &mut *ptr;
    match msg {
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = zeroed();
            BeginPaint(hwnd, &mut ps);
            EndPaint(hwnd, &ps);
            0
        }
        WM_ERASEBKGND => 1,
        WM_MOUSEMOVE => {
            let (x, y) = lparam_xy(lparam);
            let h = guide_hit_button(st, x, y);
            if h != st.hover_btn {
                st.hover_btn = h;
                guide_render(hwnd, st);
            }
            let cur = LoadCursorW(null_mut(), if h { IDC_HAND } else { IDC_ARROW });
            SetCursor(cur);
            0
        }
        WM_SETCURSOR => {
            let cur = LoadCursorW(null_mut(), IDC_HAND);
            let mut pt = cursor_pos();
            ScreenToClient(hwnd, &mut pt);
            let over = guide_hit_button(st, pt.x, pt.y);
            let c = if over { cur } else { LoadCursorW(null_mut(), IDC_ARROW) };
            SetCursor(c);
            1
        }
        WM_LBUTTONDOWN => {
            let (x, y) = lparam_xy(lparam);
            if guide_hit_button(st, x, y) {
                PostMessageW(hwnd, WM_USER_DONE, 0, 0);
            }
            0
        }
        WM_CLOSE => {
            PostMessageW(hwnd, WM_USER_DONE, 0, 0);
            0
        }
        WM_TIMER => {
            refresh_main_window();
            0
        }
        WM_KEYDOWN => {
            if wparam as u32 == VK_ESCAPE {
                GUIDE_SKIP.store(true, Ordering::Relaxed);
                PostMessageW(hwnd, WM_USER_DONE, 0, 0);
            }
            0
        }
        WM_USER_DONE => 0,
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

unsafe fn show_guide_step(
    step: usize,
    title: &str,
    body: &str,
    btn_label: &str,
    tail: GuideTail,
    x: i32,
    y: i32,
    w_dip: f32,
    h_dip: f32,
    accent: u32,
    scale: f64,
    dpi: u32,
) {
    let s = scale as f32;
    let w = guide_px(w_dip, s);
    let h = guide_px(h_dip, s);
    let t = guide_px(18.0, s);
    let (cw, ch) = match tail {
        GuideTail::Up => (w, h + t),
        GuideTail::Right => (w + t, h),
    };
    let mut st = Box::new(GuideState {
        step,
        title: title.to_string(),
        body: body.to_string(),
        btn_label: btn_label.to_string(),
        tail,
        w_dip,
        h_dip,
        scale: s,
        dpi,
        accent,
        hover_btn: false,
        win_x: x,
        win_y: y,
    });
    let ptr: *mut GuideState = &mut *st;
    GUIDE.store(ptr, Ordering::Relaxed);

    let hinst = GetModuleHandleW(null());
    let cls = wide("FloatingToolsGuide");
    let wc = WNDCLASSEXW {
        cbSize: size_of::<WNDCLASSEXW>() as UINT,
        style: 0,
        lpfnWndProc: Some(guide_wndproc),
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
    let hwnd = CreateWindowExW(
        WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
        cls.as_ptr(),
        wide("玻璃小组件引导").as_ptr(),
        WS_POPUP,
        x,
        y,
        cw,
        ch,
        null_mut(),
        null_mut(),
        hinst,
        null_mut(),
    );
    if hwnd.is_null() {
        GUIDE.store(null_mut(), Ordering::Relaxed);
        return;
    }
    disable_dwm_frame(hwnd);
    guide_render(hwnd, &st);
    ShowWindow(hwnd, SW_SHOW);
    SetForegroundWindow(hwnd);
    SetFocus(hwnd);
    SetTimer(hwnd, 99, 100, null());
    MODAL_OPEN.store(true, Ordering::Relaxed);
    let mut msg: MSG = zeroed();
    loop {
        let r = GetMessageW(&mut msg, null_mut(), 0, 0);
        if r <= 0 {
            break;
        }
        if msg.message == WM_USER_DONE && msg.hwnd == hwnd {
            break;
        }
        TranslateMessage(&msg);
        DispatchMessageW(&msg);
    }
    MODAL_OPEN.store(false, Ordering::Relaxed);
    DestroyWindow(hwnd);
    GUIDE.store(null_mut(), Ordering::Relaxed);
    drop(st);
}

unsafe fn run_onboarding(app: &mut App, scale: f64, dpi: u32, replay: bool) {
    log(if replay { "重新查看使用引导" } else { "开始首次使用引导" });
    GUIDE_SKIP.store(false, Ordering::Relaxed);
    let s = scale as f32;
    let (_, work) = monitor_rect_from_point(0, 0);
    let skipped = || GUIDE_SKIP.load(Ordering::Relaxed);

    if !skipped() {
        // 第 1 步：系统监控（展开并暂停自动收起）
        app.unhide();
        app.render_window();
        let mon_rect = monitor::guide_show_expanded();
        let (mon_cx, mon_bottom) = match mon_rect {
            Some((l, _t, r, b)) => ((l + r) / 2, b),
            None => (work.left + (work.right - work.left) / 2, work.top + 228),
        };
        let w1 = 430.0f32;
        let h1 = 280.0f32;
        let cw1 = guide_px(w1, s);
        let ch1 = guide_px(h1, s) + guide_px(18.0, s);
        let x1 = (mon_cx - cw1 / 2).clamp(work.left + 16, (work.right - cw1 - 16).max(work.left + 16));
        let y1 = (mon_bottom + guide_px(14.0, s))
            .clamp(work.top + 16, (work.bottom - ch1 - 16).max(work.top + 16));
        show_guide_step(
            1,
            "系统监控",
            "实时显示 CPU、内存、显卡、显存占用。\n\n· 按住面板可拖动；靠近屏幕边缘会自动收起，鼠标移过去再展开\n· 点右上角 ✕ 可关闭监控窗（还能在右侧悬浮窗右键菜单里重新打开）",
            "下一步",
            GuideTail::Up,
            x1,
            y1,
            w1,
            h1,
            0x2F6BFF,
            scale,
            dpi,
        );
        monitor::guide_release();
    }

    if !skipped() {
        // 第 2 步：右侧悬浮窗
        app.unhide();
        app.render_window();
        let w2 = 430.0f32;
        let h2 = 310.0f32;
        let cw2 = guide_px(w2, s) + guide_px(18.0, s);
        let ch2 = guide_px(h2, s);
        let tb_left = app.x;
        let tb_cy = app.y + app.h / 2;
        let x2 = (tb_left - cw2 - guide_px(14.0, s)).max(work.left + 16);
        let y2 = (tb_cy - ch2 / 2).clamp(work.top + 16, (work.bottom - ch2 - 16).max(work.top + 16));
        show_guide_step(
            2,
            "右侧悬浮窗",
            "四个快捷按钮，从上到下：\n\n· 独显直连 / 核显模式：切换显卡模式（支持热切换的设备无需重启）\n· 休眠：让电脑进入休眠\n· 关屏：立即熄灭屏幕\n\n按住按钮可拖动位置；移开约 1.5 秒会自动收起，贴近屏幕右边缘再展开。\n在面板上右键可打开完整设置菜单。",
            "下一步",
            GuideTail::Right,
            x2,
            y2,
            w2,
            h2,
            0x22A05A,
            scale,
            dpi,
        );
    }

    if !skipped() {
        // 第 3 步：右键设置菜单
        app.unhide();
        app.render_window();
        let w3 = 500.0f32;
        let h3 = 380.0f32;
        let cw3 = guide_px(w3, s) + guide_px(18.0, s);
        let ch3 = guide_px(h3, s);
        let tb_left = app.x;
        let tb_cy = app.y + app.h / 2;
        let x3 = (tb_left - cw3 - guide_px(14.0, s)).max(work.left + 16);
        let y3 = (tb_cy - ch3 / 2).clamp(work.top + 16, (work.bottom - ch3 - 16).max(work.top + 16));
        show_guide_step(
            3,
            "右键设置菜单",
            "在右侧悬浮窗上点击右键，可打开设置菜单：\n\n· 仅在桌面时弹出 / 风险操作弹窗 / 开机自启\n· 系统监控：显示 / 隐藏监控窗\n· 任务栏透明：启用开关及外观、色调、不透明度（Win11）\n· 桌面整理：新建格子、新建映射文件夹、一键整理、隐藏桌面图标、定时整理\n· 卸载玻璃小组件 / 退出\n\n桌面空白处右键也能打开「实用功能」；随时可在本菜单选择「使用引导」重新查看本介绍。\n（监控窗本身没有右键菜单）",
            "下一步",
            GuideTail::Right,
            x3,
            y3,
            w3,
            h3,
            0xE68C1E,
            scale,
            dpi,
        );
    }

    if !skipped() {
        // 第 4 步：桌面整理（格子）
        app.unhide();
        app.render_window();
        let des_on = desktop::is_enabled();
        let w4 = 540.0f32;
        let h4 = 372.0f32;
        let cw4 = guide_px(w4, s);
        let ch4 = guide_px(h4, s) + guide_px(18.0, s);
        let x4 = ((work.left + work.right) / 2 - cw4 / 2)
            .clamp(work.left + 16, (work.right - cw4 - 16).max(work.left + 16));
        let y4 = (work.bottom - ch4 - guide_px(64.0, s)).max(work.top + 16);
        let body4 = if des_on {
            "桌面整理的常用玩法：\n\n· 建格子：右键右侧悬浮窗 →「桌面整理」→ 新建格子 / 新建映射文件夹 / 一键整理桌面\n· 收纳图标：把桌面图标直接拖进格子；从格子拖回桌面即可取出（拖到别的窗口可发送文件）\n· 格子右键：重命名、排序方式、图标大小、外观、锁定、自动分类、删除格子\n· 桌面图标层：自动磁吸对齐网格，右键可重命名\n· 快捷键：F2 重命名、Delete 移入回收站、双击打开、Ctrl+Alt+D 隐藏 / 显示全部格子\n\n桌面整理当前已开启，可直接在桌面左上角试用。"
        } else {
            "桌面整理的常用玩法：\n\n· 建格子：右键右侧悬浮窗 →「桌面整理」→ 新建格子 / 新建映射文件夹 / 一键整理桌面\n· 收纳图标：把桌面图标直接拖进格子；从格子拖回桌面即可取出（拖到别的窗口可发送文件）\n· 格子右键：重命名、排序方式、图标大小、外观、锁定、自动分类、删除格子\n· 桌面图标层：自动磁吸对齐网格，右键可重命名\n· 快捷键：F2 重命名、Delete 移入回收站、双击打开、Ctrl+Alt+D 隐藏 / 显示全部格子\n\n点击下方按钮将立即开启桌面整理，格子会出现在桌面左上角。"
        };
        let btn4 = if des_on { "完成" } else { "启用并完成" };
        show_guide_step(
            4,
            "桌面整理（格子）",
            body4,
            btn4,
            GuideTail::Up,
            x4,
            y4,
            w4,
            h4,
            0x7B5CFF,
            scale,
            dpi,
        );
        if !des_on && !skipped() {
            write_cfg_flag("DESKORG", true);
            desktop::set_enabled(true);
            log("首次引导：已开启桌面整理");
        }
    }

    if replay {
        log("重新查看使用引导完成");
        return;
    }

    // 引导结束：确认配置开机自启
    let yes = show_glass_dialog(
        "配置开机自启",
        "引导结束。以后可在右侧悬浮窗右键菜单 →「使用引导」重新查看本引导。\n\n是否将玻璃小组件配置为开机自启？",
        "确认配置",
        Some("暂不配置"),
        scale,
        dpi,
    );
    write_autostart(yes);
    app.autostart = yes;
    set_autostart(yes);
    write_cfg_flag("INTRO_DONE", true);
    log(&format!(
        "首次引导完成，开机自启 = {}",
        if yes { "True" } else { "False" }
    ));
}

// ---------- 卸载 ----------
fn base64_encode(data: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity((data.len() + 2) / 3 * 4);
    let mut i = 0usize;
    while i < data.len() {
        let b0 = data[i] as u32;
        let b1 = if i + 1 < data.len() { data[i + 1] as u32 } else { 0 };
        let b2 = if i + 2 < data.len() { data[i + 2] as u32 } else { 0 };
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(T[((n >> 18) & 63) as usize] as char);
        out.push(T[((n >> 12) & 63) as usize] as char);
        if i + 1 < data.len() {
            out.push(T[((n >> 6) & 63) as usize] as char);
        } else {
            out.push('=');
        }
        if i + 2 < data.len() {
            out.push(T[(n & 63) as usize] as char);
        } else {
            out.push('=');
        }
        i += 3;
    }
    out
}

fn gpu_task_exists() -> bool {
    let mut cmd = Command::new("schtasks.exe");
    cmd.args(["/query", "/tn", "SleepScreenTool-GpuMode"]);
    cmd.creation_flags(CREATE_NO_WINDOW);
    cmd.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    cmd.status().map(|st| st.success()).unwrap_or(false)
}

unsafe fn perform_uninstall(scale: f64, dpi: u32) -> bool {
    log("开始卸载玻璃小组件");
    let dir = exe_dir();
    let dir_esc = dir.to_string_lossy().replace('\'', "''");
    let pid = std::process::id();
    let task_exists = gpu_task_exists();
    let script = r#"$pid0=__PID__;
for($i=0;$i -lt 80;$i++){
  if(-not (Get-Process -Id $pid0 -ErrorAction SilentlyContinue)){ break }
  Start-Sleep -Milliseconds 100
}
try { Unregister-ScheduledTask -TaskName 'SleepScreenTool-GpuMode' -Confirm:$false -ErrorAction SilentlyContinue } catch {}
try { & schtasks.exe /delete /tn 'SleepScreenTool-GpuMode' /f 2>$null | Out-Null } catch {}
try { Remove-ItemProperty -Path 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run' -Name '玻璃小组件' -ErrorAction SilentlyContinue } catch {}
try { Remove-ItemProperty -Path 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run' -Name '悬浮窗小工具' -ErrorAction SilentlyContinue } catch {}
try { Remove-Item -Path 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\玻璃小组件' -Recurse -Force -ErrorAction SilentlyContinue } catch {}
try { Remove-Item -Path 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\悬浮窗小工具' -Recurse -Force -ErrorAction SilentlyContinue } catch {}
$fs=@('玻璃小组件.log','悬浮窗小工具.log','SleepScreenTool.gpu.log','SleepScreenTool.gpu.result','SleepScreenTool.gpu.plan','SleepScreenTool.gpu.channels','SleepScreenTool.gpumode','SleepScreenTool.videoidle.bak','SleepScreenTool.setup-task.ps1');
foreach($f in $fs){ try { Remove-Item -LiteralPath (Join-Path $env:TEMP $f) -Force -ErrorAction SilentlyContinue } catch {} }
try {
  Add-Type -AssemblyName Microsoft.VisualBasic
  [Microsoft.VisualBasic.FileIO.FileSystem]::DeleteDirectory('__DIR__', 'OnlyErrorDialogs', 'SendToRecycleBin')
} catch {}
"#
    .replace("__PID__", &pid.to_string())
    .replace("__DIR__", &dir_esc);
    let mut u16bytes = Vec::with_capacity(script.len() * 2);
    for u in script.encode_utf16() {
        u16bytes.extend_from_slice(&u.to_le_bytes());
    }
    let b64 = base64_encode(&u16bytes);
    let params = format!(
        "-NoProfile -ExecutionPolicy Bypass -WindowStyle Hidden -EncodedCommand {}",
        b64
    );
    if task_exists {
        let ret = ShellExecuteW(
            null_mut(),
            wide("runas").as_ptr(),
            wide("powershell.exe").as_ptr(),
            wide(&params).as_ptr(),
            null(),
            0,
        );
        if (ret as isize) <= 32 {
            log("管理员权限被拒绝，卸载已取消");
            show_tip(
                "需要管理员权限移除显卡切换任务，卸载已取消。",
                "玻璃小组件",
                scale,
                dpi,
            );
            return false;
        }
    } else {
        let mut cmd = Command::new("powershell.exe");
        cmd.arg("-NoProfile")
            .arg("-ExecutionPolicy")
            .arg("Bypass")
            .arg("-WindowStyle")
            .arg("Hidden")
            .arg("-EncodedCommand")
            .arg(&b64);
        cmd.creation_flags(CREATE_NO_WINDOW);
        cmd.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
        if let Err(e) = cmd.spawn() {
            log(&format!("启动卸载清理失败: {}", e));
            show_tip(
                &format!("启动卸载清理失败：\n{}", e),
                "玻璃小组件",
                scale,
                dpi,
            );
            return false;
        }
    }
    set_autostart(false);
    log("卸载清理已启动，安装目录将移入回收站");
    true
}

// ---------- 配置 / 自愈 ----------
fn migrate_old_files() {
    let dir = exe_dir();
    let pairs = [
        ("悬浮窗小工具.cfg", "玻璃小组件.cfg"),
        ("悬浮窗小工具.boxes", "玻璃小组件.boxes"),
        ("悬浮窗小工具.diconse", "玻璃小组件.diconse"),
        ("悬浮窗小工具.openstats", "玻璃小组件.openstats"),
        ("悬浮窗小工具.hidden", "玻璃小组件.hidden"),
    ];
    for (old, new) in pairs {
        let o = dir.join(old);
        let n = dir.join(new);
        if o.exists() && !n.exists() {
            let _ = fs::rename(&o, &n);
        }
    }
}

fn exe_dir() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|p| p.to_path_buf()))
        .unwrap_or_else(|| PathBuf::from("."))
}

fn cfg_path() -> PathBuf {
    exe_dir().join("玻璃小组件.cfg")
}

fn read_cfg_flag(key: &str, default: bool) -> bool {
    if let Ok(text) = fs::read_to_string(cfg_path()) {
        for line in text.lines() {
            if let Some((k, v)) = line.split_once('=') {
                if k.trim() == key {
                    return v.trim() == "1";
                }
            }
        }
    }
    default
}

fn write_cfg_flag(key: &str, v: bool) {
    write_cfg_values(&[(key, if v { "1" } else { "0" })]);
}

fn read_cfg_value(key: &str) -> Option<String> {
    fs::read_to_string(cfg_path()).ok().and_then(|text| {
        text.lines().find_map(|line| {
            let (k, v) = line.split_once('=')?;
            if k.trim() == key {
                Some(v.trim().to_string())
            } else {
                None
            }
        })
    })
}

fn write_cfg_values(pairs: &[(&str, &str)]) {
    let mut lines: Vec<String> = fs::read_to_string(cfg_path())
        .map(|t| {
            t.lines()
                .filter(|l| !l.trim().is_empty())
                .map(|l| l.to_string())
                .collect()
        })
        .unwrap_or_default();
    for (key, val) in pairs {
        let mut found = false;
        for l in lines.iter_mut() {
            if let Some((k, _)) = l.split_once('=') {
                if k.trim() == *key {
                    *l = format!("{}={}", key, val);
                    found = true;
                    break;
                }
            }
        }
        if !found {
            lines.push(format!("{}={}", key, val));
        }
    }
    let _ = fs::write(cfg_path(), format!("{}\n", lines.join("\n")));
}

fn read_only_on_desktop() -> bool {
    read_cfg_flag("ONLY_ON_DESKTOP", false)
}

fn write_only_on_desktop(v: bool) {
    write_cfg_flag("ONLY_ON_DESKTOP", v);
}

fn read_risk_popup() -> bool {
    read_cfg_flag("RISK_POPUP", true)
}

fn write_risk_popup(v: bool) {
    write_cfg_flag("RISK_POPUP", v);
}

fn read_monitor_enabled() -> bool {
    read_cfg_flag("MONITOR", true)
}

fn write_monitor_enabled(v: bool) {
    write_cfg_flag("MONITOR", v);
}

fn read_autostart() -> bool {
    read_cfg_flag("AUTOSTART", true)
}

fn write_autostart(v: bool) {
    write_cfg_flag("AUTOSTART", v);
}

fn self_heal_video_idle() {
    let path = video_idle_state_path();
    if let Ok(text) = fs::read_to_string(&path) {
        let parts: Vec<&str> = text.trim().split(',').collect();
        if parts.len() == 2 {
            if let (Ok(a), Ok(d)) = (parts[0].trim().parse::<i32>(), parts[1].trim().parse::<i32>()) {
                set_video_idle_value(a, d);
                log(&format!(
                    "发现上次未完成的关屏操作，已还原显示器超时 交流={} 直流={}",
                    a, d
                ));
            }
        }
        let _ = fs::remove_file(&path);
    }
}

// ---------- 应用状态 ----------
struct App {
    hwnd: HWND,
    dpi: u32,
    scale: f64,

    x: i32,
    y: i32,
    w: i32,
    h: i32,
    saved_x: i32,
    saved_y: i32,
    saved_w: i32,
    saved_h: i32,

    hidden_to: Option<Edge>,
    hover_tag: Option<usize>,
    only_on_desktop: bool,
    risk_popup: bool,
    autostart: bool,
    monitor_on: bool,
    menu_open: bool,
    taskbar_cfg: taskbar::Config,
    taskbar_rt: taskbar::Runtime,

    dragging: bool,
    moved: bool,
    suppress_dock: bool,
    down_pt: POINT,
    down_loc: (i32, i32),
    down_tag: Option<usize>,
    down_at: u64,
    shown_at: u64,
    away_since: Option<u64>,
    hover_since: Option<u64>,
    mouse_tracking: bool,

    hand_cursor: HCURSOR,
    arrow_cursor: HCURSOR,

    glass: GlassRenderer,
}

static APP: AtomicPtr<App> = AtomicPtr::new(null_mut());

pub fn main_hwnd() -> HWND {
    let p = APP.load(Ordering::Relaxed);
    if p.is_null() {
        null_mut()
    } else {
        unsafe { (*p).hwnd }
    }
}

unsafe fn refresh_main_window() {
    let ptr = APP.load(Ordering::Relaxed);
    if ptr.is_null() {
        return;
    }
    let app = &mut *ptr;
    if app.hwnd.is_null() || app.menu_open {
        return;
    }
    app.render_window();
}

impl App {
    fn edge_px(&self) -> i32 {
        px(30.0, self.scale)
    }
    fn hide_strip(&self) -> i32 {
        px(5.0, self.scale)
    }
    fn hot_pad(&self) -> i32 {
        px(6.0, self.scale)
    }
    fn drag_min(&self) -> i32 {
        px(4.0, self.scale)
    }

    fn get_button_tag_at(&self, lx: i32, ly: i32) -> Option<usize> {
        if self.hidden_to.is_some() {
            return None;
        }
        let s = self.scale;
        let left_x = (BODY_LEFT_DIP * s) as f32;
        let right_x = (BODY_RIGHT_DIP * s) as f32;
        let top_y = (BODY_TOP_DIP * s) as f32;
        let bot_y = (BODY_BOT_DIP * s) as f32;
        let x = lx as f32;
        let y = ly as f32;
        if x < left_x || x > right_x || y < top_y || y >= bot_y {
            return None;
        }
        let slice_h = (bot_y - top_y) / 4.0;
        let idx = ((y - top_y) / slice_h).floor() as i32;
        if idx < 0 || idx > 3 {
            return None;
        }
        Some(idx as usize)
    }

    fn get_dock_edge(&self) -> Option<Edge> {
        let wa = work_area_for_rect(self.x, self.y, self.w, self.h);
        let edge = self.edge_px();
        if self.x <= wa.left + edge {
            Some(Edge::Left)
        } else if self.x + self.w >= wa.right - edge {
            Some(Edge::Right)
        } else if self.y <= wa.top + edge {
            Some(Edge::Top)
        } else if self.y + self.h >= wa.bottom - edge {
            Some(Edge::Bottom)
        } else {
            None
        }
    }

    unsafe fn set_cursor_style(&self) {
        let cur = if self.hover_tag.is_some() {
            self.hand_cursor
        } else {
            self.arrow_cursor
        };
        SetCursor(cur);
    }

    unsafe fn render_window(&mut self) {
        if self.hwnd.is_null() {
            return;
        }
        let s = self.scale as f32;
        let w = self.w;
        let h = self.h;
        if self.hidden_to.is_some() {
            let vertical = w <= h;
            let bar_w = 3.0f32.max(3.0 * s);
            let (bx, by, bw, bh) = if vertical {
                (
                    w as f32 - bar_w - 1.0 * s,
                    14.0 * s,
                    bar_w,
                    h as f32 - 28.0 * s,
                )
            } else {
                (
                    14.0 * s,
                    h as f32 - bar_w - 1.0 * s,
                    w as f32 - 28.0 * s,
                    bar_w,
                )
            };
            let rad = bar_w / 2.0;
            self.glass.render(
                self.hwnd, self.x, self.y, w, h, true, bx, by, bw, bh, rad, 0.0, 0.0, 0.0,
                0.0, 0.0, 0.0, s, -1, 0,
            );
        } else {
            let left_x = (BODY_LEFT_DIP * self.scale) as f32;
            let right_x = (BODY_RIGHT_DIP * self.scale) as f32;
            let top_y = (BODY_TOP_DIP * self.scale) as f32;
            let bot_y = (BODY_BOT_DIP * self.scale) as f32;
            let slant = (BODY_SLANT_DIP * self.scale) as f32;
            let cut = (BODY_CUT_DIP * self.scale) as f32;
            let hi = match self.hover_tag {
                Some(i) => i as i32,
                None => -1,
            };
            let accent = if hi >= 0 {
                BUTTONS[hi as usize].accent
            } else {
                0
            };
            self.glass.render(
                self.hwnd, self.x, self.y, w, h, false, 0.0, 0.0, 0.0, 0.0, 0.0, left_x,
                right_x, top_y, bot_y, slant, cut, s, hi, accent,
            );
        }
    }

    unsafe fn hide_to(&mut self, edge: Edge) {
        if self.hidden_to.is_none() {
            self.saved_x = self.x;
            self.saved_y = self.y;
            self.saved_w = self.w;
            self.saved_h = self.h;
        }
        let wa = work_area_for_rect(self.x, self.y, self.w, self.h);
        let strip = self.hide_strip();
        match edge {
            Edge::Left => {
                self.x = wa.left;
                self.y = self.saved_y;
                self.w = strip;
                self.h = self.saved_h;
            }
            Edge::Right => {
                self.x = wa.right - strip;
                self.y = self.saved_y;
                self.w = strip;
                self.h = self.saved_h;
            }
            Edge::Top => {
                self.x = self.saved_x;
                self.y = wa.top;
                self.w = self.saved_w;
                self.h = strip;
            }
            Edge::Bottom => {
                self.x = self.saved_x;
                self.y = wa.bottom - strip;
                self.w = self.saved_w;
                self.h = strip;
            }
        }
        self.hover_tag = None;
        self.hidden_to = Some(edge);
        self.away_since = None;
        self.hover_since = None;
        self.set_cursor_style();
        KillTimer(self.hwnd, TIMER_ANIM);
        self.render_window();
    }

    unsafe fn unhide(&mut self) {
        if self.hidden_to.is_none() {
            return;
        }
        if self.saved_w > 0 && self.saved_h > 0 {
            self.x = self.saved_x;
            self.y = self.saved_y;
            self.w = self.saved_w;
            self.h = self.saved_h;
        }
        self.hover_tag = None;
        self.hidden_to = None;
        self.hover_since = None;
        self.away_since = None;
        self.shown_at = GetTickCount64();
        self.set_cursor_style();
        self.render_window();
        SetTimer(self.hwnd, TIMER_ANIM, 33, null());
    }

    unsafe fn dock_tick(&mut self) {
        let now = GetTickCount64();
        if self.suppress_dock || self.dragging {
            self.away_since = None;
            self.hover_since = None;
            return;
        }
        if self.menu_open {
            return;
        }
        let cur = cursor_pos();
        if let Some(edge) = self.hidden_to {
            let pad = self.hot_pad();
            let hot = cur.x >= self.x - pad
                && cur.x <= self.x + self.w + pad
                && cur.y >= self.y - pad
                && cur.y <= self.y + self.h + pad;
            let probe_pad = px(24.0, self.scale);
            let (probe_x, probe_y) = match edge {
                Edge::Right => (self.x - probe_pad, cur.y),
                Edge::Left => (self.x + self.w + probe_pad, cur.y),
                Edge::Top => (cur.x, self.y + self.h + probe_pad),
                Edge::Bottom => (cur.x, self.y - probe_pad),
            };
            let on_desktop = is_desktop_at(probe_x, probe_y);
            let may_show = !self.only_on_desktop || on_desktop;
            let need_ms = if on_desktop {
                SHOW_DELAY_MS
            } else {
                SHOW_DELAY_BUSY_MS
            };
            if hot && may_show {
                match self.hover_since {
                    None => self.hover_since = Some(now),
                    Some(t) => {
                        if now.saturating_sub(t) >= need_ms {
                            self.unhide();
                            return;
                        }
                    }
                }
            } else {
                self.hover_since = None;
            }
            if self.get_dock_edge().is_none() {
                self.unhide();
            }
            return;
        }
        self.hover_since = None;
        let edge = self.get_dock_edge();
        if edge.is_none() {
            self.away_since = None;
            return;
        }
        let inside = cur.x >= self.x
            && cur.x < self.x + self.w
            && cur.y >= self.y
            && cur.y < self.y + self.h;
        if inside {
            self.away_since = None;
        } else {
            if self.hover_tag.is_some() {
                self.hover_tag = None;
                self.set_cursor_style();
                self.render_window();
            }
            match self.away_since {
                None => self.away_since = Some(now),
                Some(t) => {
                    if now.saturating_sub(t) >= HIDE_DELAY_MS {
                        self.hide_to(edge.unwrap());
                    }
                }
            }
        }
    }

    unsafe fn on_mouse_move(&mut self, lparam: LPARAM) {
        let (x, y) = lparam_xy(lparam);
        if self.dragging {
            let cur = cursor_pos();
            let dx = cur.x - self.down_pt.x;
            let dy = cur.y - self.down_pt.y;
            if !self.moved
                && (dx.abs() > self.drag_min() || dy.abs() > self.drag_min())
            {
                self.moved = true;
            }
            if self.moved {
                let nx = self.down_loc.0 + dx;
                let ny = self.down_loc.1 + dy;
                if nx != self.x || ny != self.y {
                    self.x = nx;
                    self.y = ny;
                    self.glass.move_layered(nx, ny);
                }
            }
            return;
        }
        if !self.mouse_tracking {
            let mut tme = TRACKMOUSEEVENT {
                cbSize: size_of::<TRACKMOUSEEVENT>() as DWORD,
                dwFlags: TME_LEAVE,
                hwndTrack: self.hwnd,
                dwHoverTime: 0,
            };
            TrackMouseEvent(&mut tme);
            self.mouse_tracking = true;
        }
        let tag = self.get_button_tag_at(x, y);
        if tag != self.hover_tag {
            self.hover_tag = tag;
            self.set_cursor_style();
            self.render_window();
        }
    }

    unsafe fn on_mouse_leave(&mut self) {
        self.mouse_tracking = false;
        if self.dragging {
            return;
        }
        if self.hover_tag.is_some() {
            self.hover_tag = None;
            self.set_cursor_style();
            self.render_window();
        }
    }

    unsafe fn on_lbutton_down(&mut self, lparam: LPARAM) {
        let (x, y) = lparam_xy(lparam);
        self.suppress_dock = true;
        self.dragging = true;
        self.moved = false;
        self.down_pt = cursor_pos();
        self.down_loc = (self.x, self.y);
        self.down_tag = self.get_button_tag_at(x, y);
        self.down_at = GetTickCount64();
        SetCapture(self.hwnd);
    }

    unsafe fn on_lbutton_up(&mut self) {
        if !self.dragging {
            return;
        }
        let was_moved = self.moved;
        let tag = self.down_tag;
        self.dragging = false;
        self.moved = false;
        self.suppress_dock = false;
        ReleaseCapture();
        if self.hidden_to.is_some() {
            return;
        }
        if was_moved {
            return;
        }
        let tag = match tag {
            Some(t) => t,
            None => return,
        };
        let now = GetTickCount64();
        if self.shown_at != 0 && self.down_at < self.shown_at + CLICK_GUARD_MS {
            log("展开后的保护期内点击，已忽略");
            return;
        }
        let held = now.saturating_sub(self.down_at);
        if held < 60 {
            log(&format!("点击过快({}ms)，已忽略", held));
            return;
        }
        self.hover_tag = None;
        self.set_cursor_style();
        self.render_window();
        match tag {
            0 => invoke_gpu_mode_reboot("dgpu", self.scale, self.dpi, self.risk_popup),
            1 => invoke_gpu_mode_reboot("igpu", self.scale, self.dpi, self.risk_popup),
            2 => invoke_sleep(self.scale, self.dpi, self.risk_popup),
            3 => invoke_screen_off(self.scale, self.dpi),
            _ => {}
        }
    }

    unsafe fn on_rbutton_up(&mut self) {
        self.hover_tag = None;
        self.set_cursor_style();
        self.render_window();
        let cur = cursor_pos();
        let menu = CreatePopupMenu();
        if menu.is_null() {
            return;
        }
        let item1 = wide("仅在桌面时弹出");
        let flags1 = MF_STRING | if self.only_on_desktop { MF_CHECKED } else { 0 };
        AppendMenuW(menu, flags1, 1, item1.as_ptr());
        let item_risk = wide("风险操作弹窗");
        let flags_risk = MF_STRING | if self.risk_popup { MF_CHECKED } else { 0 };
        AppendMenuW(menu, flags_risk, 2, item_risk.as_ptr());
        let item_auto = wide("开机自启");
        let flags_auto = MF_STRING | if self.autostart { MF_CHECKED } else { 0 };
        AppendMenuW(menu, flags_auto, 3, item_auto.as_ptr());
        let item_mon = wide("系统监控");
        let flags_mon = MF_STRING | if self.monitor_on { MF_CHECKED } else { 0 };
        AppendMenuW(menu, flags_mon, 4, item_mon.as_ptr());
        let tb_menu = CreatePopupMenu();
        if !tb_menu.is_null() {
            taskbar::append_settings_menu(tb_menu, &self.taskbar_cfg);
            let item_tb = wide("任务栏透明");
            AppendMenuW(menu, MF_POPUP, tb_menu as usize, item_tb.as_ptr());
        }
        desktop::append_menu(menu);
        let item_guide = wide("使用引导");
        AppendMenuW(menu, MF_STRING, 7, item_guide.as_ptr());
        AppendMenuW(menu, MF_SEPARATOR, 0, null());
        let item5 = wide("卸载玻璃小组件");
        AppendMenuW(menu, MF_STRING, 5, item5.as_ptr());
        let item6 = wide("退出");
        AppendMenuW(menu, MF_STRING, 6, item6.as_ptr());
        self.menu_open = true;
        SetForegroundWindow(self.hwnd);
        let cmd = TrackPopupMenu(
            menu,
            TPM_RIGHTBUTTON | TPM_RETURNCMD,
            cur.x,
            cur.y,
            0,
            self.hwnd,
            null(),
        );
        DestroyMenu(menu);
        PostMessageW(self.hwnd, WM_NULL, 0, 0);
        self.menu_open = false;
        if desktop::handle_menu_command(cmd as usize) {
        } else if taskbar::handle_menu_command(cmd as usize, &mut self.taskbar_cfg) {
            taskbar::save_config(&self.taskbar_cfg);
            self.taskbar_rt.tick(&self.taskbar_cfg);
            log(&format!(
                "任务栏透明设置: {}",
                taskbar::summary(&self.taskbar_cfg)
            ));
        } else if cmd == 1 {
            self.only_on_desktop = !self.only_on_desktop;
            write_only_on_desktop(self.only_on_desktop);
            log(&format!(
                "仅桌面弹出 = {}",
                if self.only_on_desktop { "True" } else { "False" }
            ));
        } else if cmd == 2 {
            self.risk_popup = !self.risk_popup;
            write_risk_popup(self.risk_popup);
            log(&format!(
                "风险操作弹窗 = {}",
                if self.risk_popup { "True" } else { "False" }
            ));
        } else if cmd == 3 {
            self.autostart = !self.autostart;
            write_autostart(self.autostart);
            set_autostart(self.autostart);
            log(&format!(
                "开机自启 = {}",
                if self.autostart { "True" } else { "False" }
            ));
        } else if cmd == 4 {
            self.monitor_on = !self.monitor_on;
            write_monitor_enabled(self.monitor_on);
            if self.monitor_on {
                monitor::start_monitor(self.hwnd as isize);
            } else {
                monitor::stop_monitor();
            }
            log(&format!(
                "系统监控 = {}",
                if self.monitor_on { "True" } else { "False" }
            ));
        } else if cmd == 7 {
            let (sc, dp) = (self.scale, self.dpi);
            run_onboarding(self, sc, dp, true);
        } else if cmd == 5 {
            log("用户点击了卸载选项");
            if show_glass_dialog(
                "卸载玻璃小组件？",
                "将退出程序、移除开机自启与显卡切换任务，并把安装目录移入回收站。",
                "确认卸载",
                Some("取消"),
                self.scale,
                self.dpi,
            ) {
                if perform_uninstall(self.scale, self.dpi) {
                    DestroyWindow(self.hwnd);
                }
            } else {
                log("用户取消了卸载");
            }
        } else if cmd == 6 {
            monitor::stop_monitor();
            DestroyWindow(self.hwnd);
        }
    }
}

unsafe extern "system" fn taskbar_win_event(
    _hook: HANDLE,
    event: DWORD,
    hwnd: HWND,
    id_object: i32,
    id_child: i32,
    _thread: DWORD,
    _time: DWORD,
) {
    let relevant = if event == EVENT_OBJECT_LOCATIONCHANGE {
        if id_object != OBJID_WINDOW || id_child != 0 || hwnd.is_null() {
            false
        } else {
            let fg = GetForegroundWindow();
            if fg.is_null() {
                false
            } else {
                let root = GetAncestor(fg, 2); // GA_ROOT
                !root.is_null() && root == hwnd
            }
        }
    } else {
        true
    };
    if !relevant {
        return;
    }
    let ptr = APP.load(Ordering::Relaxed);
    if ptr.is_null() {
        return;
    }
    let hwnd_main = (*ptr).hwnd;
    if !hwnd_main.is_null() {
        PostMessageW(hwnd_main, WM_TASKBAR_EVENT, 0, 0);
    }
}

/// 前景切换、最小化/还原、前台窗口位置尺寸变化（最大化/还原/全屏）时立即触发任务栏状态检测，
/// 不再依赖 250ms 定时器。
unsafe fn install_taskbar_win_events() {
    let _ = SetWinEventHook(
        EVENT_SYSTEM_FOREGROUND,
        EVENT_SYSTEM_FOREGROUND,
        null_mut(),
        Some(taskbar_win_event),
        0,
        0,
        WINEVENT_OUTOFCONTEXT,
    );
    let _ = SetWinEventHook(
        EVENT_SYSTEM_MINIMIZESTART,
        EVENT_SYSTEM_MINIMIZEEND,
        null_mut(),
        Some(taskbar_win_event),
        0,
        0,
        WINEVENT_OUTOFCONTEXT,
    );
    let _ = SetWinEventHook(
        EVENT_OBJECT_LOCATIONCHANGE,
        EVENT_OBJECT_LOCATIONCHANGE,
        null_mut(),
        Some(taskbar_win_event),
        0,
        0,
        WINEVENT_OUTOFCONTEXT,
    );
}

/// 延后到消息循环已启动后再做的初始化：任务栏注入 / 桌面整理 / 监控窗 / 引导等
unsafe fn finish_startup(app: &mut App) {
    app.taskbar_rt.tick(&app.taskbar_cfg);
    SetTimer(app.hwnd, TIMER_TASKBAR, TASKBAR_TICK_MS, null());
    install_taskbar_win_events();

    let scale = app.scale;
    let dpi = app.dpi;
    log("已隐藏任务栏图标，启用分层圆角窗口");
    desktop::init(scale, dpi);
    desktop::set_enabled(read_cfg_flag("DESKORG", false));
    desktop::set_hide_icons(read_cfg_flag("DESKORG_HIDE_ICONS", false));

    if app.monitor_on {
        monitor::start_monitor(app.hwnd as isize);
        log("系统监控已启动");
    }

    let plan_script = gpu_script_path();
    if plan_script.exists() {
        refresh_gpu_plans_async(plan_script);
    }

    let intro_done = read_cfg_flag("INTRO_DONE", false);
    if !intro_done {
        run_onboarding(app, scale, dpi, false);
    }

    self_heal_video_idle();

    SetTimer(app.hwnd, TIMER_DOCK, 120, null());
    if app.hidden_to.is_none() {
        SetTimer(app.hwnd, TIMER_ANIM, 33, null());
    }
}

static LAST_TOPMOST_REPAIR: AtomicU64 = AtomicU64::new(0);

/// 修复掉出置顶层的窗口：一些窗口（本程序悬浮栏、其他应用的桌面宠物/浮层）带有
/// WS_EX_TOPMOST 样式位，但系统层级重排后（显示桌面/桌面激活/壳层重排）会掉到普通
/// 窗口之下并长期被遮挡。扫描 z-order，把排在普通窗口之后的置顶样式窗口重新置顶。
unsafe fn repair_topmost_windows() {
    let now = GetTickCount64();
    let last = LAST_TOPMOST_REPAIR.load(Ordering::Relaxed);
    if now.saturating_sub(last) < 400 {
        return;
    }
    LAST_TOPMOST_REPAIR.store(now, Ordering::Relaxed);
    let mut demoted: Vec<HWND> = Vec::new();
    let mut normal_seen = false;
    let mut h = GetTopWindow(null_mut());
    let mut guard = 0;
    while !h.is_null() && guard < 1024 {
        guard += 1;
        if IsWindowVisible(h) != 0 && IsIconic(h) == 0 {
            let mut cloaked: u32 = 0;
            let hr = DwmGetWindowAttribute(
                h,
                DWMWA_CLOAKED,
                &mut cloaked as *mut u32 as *mut c_void,
                size_of::<u32>() as DWORD,
            );
            if !(hr >= 0 && cloaked != 0) {
                let ex = GetWindowLongPtrW(h, GWL_EXSTYLE) as u32;
                if (ex & WS_EX_TOPMOST) != 0 {
                    if normal_seen {
                        demoted.push(h);
                    }
                } else {
                    normal_seen = true;
                }
            }
        }
        h = GetWindow(h, GW_HWNDNEXT);
    }
    for hw in demoted {
        SetWindowPos(
            hw,
            HWND_TOPMOST,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        );
    }
}

unsafe extern "system" fn main_wndproc(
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
    if MODAL_OPEN.load(Ordering::Relaxed)
        && matches!(
            msg,
            WM_MOUSEMOVE
                | WM_LBUTTONDOWN
                | WM_LBUTTONUP
                | WM_RBUTTONUP
                | WM_MOUSELEAVE
                | WM_SETCURSOR
        )
    {
        return 0;
    }
    let dcmd = desktop::desktop_cmd_message();
    if dcmd != 0 && msg == dcmd {
        if !MODAL_OPEN.load(Ordering::Relaxed) {
            desktop::handle_desktop_ctx_cmd(wparam);
        }
        return 0;
    }
    let tb_created = taskbar::taskbar_created_message();
    if tb_created != 0 && msg == tb_created {
        app.taskbar_rt.invalidate();
        app.taskbar_rt.tick(&app.taskbar_cfg);
        desktop::on_explorer_restarted();
        return 0;
    }
    match msg {
        WM_APP_STARTUP => {
            finish_startup(app);
            0
        }
        WM_TIMER => {
            if MODAL_OPEN.load(Ordering::Relaxed) || app.menu_open {
                return 0;
            }
            if wparam == TIMER_DOCK {
                app.dock_tick();
                desktop::tick();
                repair_topmost_windows();
            } else if wparam == TIMER_ANIM {
                if !app.menu_open && app.hidden_to.is_none() {
                    app.render_window();
                }
            } else if wparam == TIMER_TASKBAR {
                app.taskbar_rt.tick(&app.taskbar_cfg);
            }
            0
        }
        WM_TASKBAR_EVENT => {
            if !MODAL_OPEN.load(Ordering::Relaxed) {
                app.taskbar_rt.tick(&app.taskbar_cfg);
                desktop::on_foreground_changed();
            }
            0
        }
        WM_HOTKEY => {
            if wparam as usize == desktop::HOTKEY_BOXES_ID {
                desktop::on_hotkey();
            }
            0
        }
        WM_DISPLAYCHANGE | WM_DPICHANGED => {
            desktop::on_display_changed_hook();
            0
        }
        WM_MOUSEMOVE => {
            app.on_mouse_move(lparam);
            0
        }
        WM_MOUSELEAVE => {
            app.on_mouse_leave();
            0
        }
        WM_LBUTTONDOWN => {
            app.on_lbutton_down(lparam);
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
        WM_CAPTURECHANGED => {
            app.dragging = false;
            app.moved = false;
            app.suppress_dock = false;
            0
        }
        WM_SETCURSOR => {
            app.set_cursor_style();
            1
        }
        m if m == WM_MONITOR_MENU => {
            app.on_rbutton_up();
            0
        }
        m if m == WM_MONITOR_CLOSED => {
            if app.monitor_on {
                app.monitor_on = false;
                write_monitor_enabled(false);
                log("系统监控 = False");
            }
            0
        }
        WM_ERASEBKGND => 1,
        WM_DESTROY => {
            KillTimer(hwnd, TIMER_DOCK);
            KillTimer(hwnd, TIMER_ANIM);
            KillTimer(hwnd, TIMER_TASKBAR);
            app.taskbar_rt.shutdown();
            desktop::shutdown();
            monitor::stop_monitor();
            PostQuitMessage(0);
            0
        }
        WM_PAINT => DefWindowProcW(hwnd, msg, wparam, lparam),
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

unsafe fn enable_dpi_awareness() -> i32 {
    if SetProcessDpiAwarenessContext((-4isize) as *mut c_void) != 0 {
        return 4;
    }
    if SetProcessDpiAwareness(2) == 0 {
        return 3;
    }
    if SetProcessDPIAware() != 0 {
        return 2;
    }
    0
}

unsafe fn get_system_dpi() -> u32 {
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

fn run() {
    unsafe {
        let mode = enable_dpi_awareness();
        let dpi = get_system_dpi();
        let scale = dpi as f64 / 96.0;

        migrate_old_files();

        if std::env::args().any(|a| a == "--uninstall") {
            let cls = wide("SleepGlassMain");
            let running = FindWindowW(cls.as_ptr(), null());
            if !running.is_null() {
                PostMessageW(running, WM_CLOSE, 0, 0);
                for _ in 0..25 {
                    std::thread::sleep(std::time::Duration::from_millis(100));
                    if FindWindowW(cls.as_ptr(), null()).is_null() {
                        break;
                    }
                }
            }
            if show_glass_dialog(
                "卸载玻璃小组件？",
                "将退出程序、移除开机自启与显卡切换任务，并把安装目录移入回收站。",
                "确认卸载",
                Some("取消"),
                scale,
                dpi,
            ) {
                perform_uninstall(scale, dpi);
            } else {
                log("用户取消了卸载");
            }
            return;
        }

        // 单实例
        let mutex = CreateMutexW(null_mut(), 0, wide("Global\\FloatingTools_Mutex_7C2E").as_ptr());
        if !mutex.is_null() && GetLastError() == ERROR_ALREADY_EXISTS {
            return;
        }

        let W = px(WIN_W_DIP, scale);
        let H = px(WIN_H_DIP, scale);
        let (_, wa0) = monitor_rect_from_point(0, 0);
        let start_y = wa0.top + (wa0.height() - H) / 2;
        let full_x = wa0.right - W;
        let hide_strip = px(5.0, scale);

        let mut ax = full_x;
        let mut ay = start_y;
        let mut aw = W;
        let mut ah = H;
        let mut hidden_to: Option<Edge> = None;
        if START_FOLDED {
            ax = wa0.right - hide_strip;
            ay = start_y;
            aw = hide_strip;
            ah = H;
            hidden_to = Some(Edge::Right);
        }

        let only_on_desktop = read_only_on_desktop();
        let risk_popup = read_risk_popup();
        let autostart = read_autostart();
        let intro_done = read_cfg_flag("INTRO_DONE", false);
        let monitor_on = if intro_done { read_monitor_enabled() } else { true };
        let taskbar_cfg = taskbar::load_config();
        taskbar::init_messages();
        let content = build_content_layer(scale, W, H);

        log(&format!(
            "===== 玻璃小组件(Rust) 启动 (DPI={}, mode={}) =====",
            dpi, mode
        ));
        if intro_done {
            set_autostart(autostart);
        }

        let hinst = GetModuleHandleW(null());
        let cls = wide("SleepGlassMain");
        let wc = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as UINT,
            style: 0,
            lpfnWndProc: Some(main_wndproc),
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

        let title = wide("玻璃小组件");
        let hwnd = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            cls.as_ptr(),
            title.as_ptr(),
            WS_POPUP,
            ax,
            ay,
            aw,
            ah,
            null_mut(),
            null_mut(),
            hinst,
            null_mut(),
        );
        if !hwnd.is_null() {
            disable_dwm_frame(hwnd);
        }
        if hwnd.is_null() {
            log("创建窗口失败");
            return;
        }

        let mut glass = GlassRenderer::new();
        glass.set_content(W, H, content);
        let mut app = Box::new(App {
            hwnd,
            dpi,
            scale,
            x: ax,
            y: ay,
            w: aw,
            h: ah,
            saved_x: full_x,
            saved_y: start_y,
            saved_w: W,
            saved_h: H,
            hidden_to,
            hover_tag: None,
            only_on_desktop,
            risk_popup,
            autostart,
            monitor_on,
            menu_open: false,
            taskbar_cfg,
            taskbar_rt: taskbar::Runtime::new(),
            dragging: false,
            moved: false,
            suppress_dock: false,
            down_pt: POINT::default(),
            down_loc: (0, 0),
            down_tag: None,
            down_at: 0,
            shown_at: 0,
            away_since: None,
            hover_since: None,
            mouse_tracking: false,
            hand_cursor: LoadCursorW(null_mut(), IDC_HAND),
            arrow_cursor: LoadCursorW(null_mut(), IDC_ARROW),
            glass,
        });
        let ptr: *mut App = &mut *app;
        APP.store(ptr, Ordering::Relaxed);

        SetWindowPos(
            hwnd,
            HWND_TOPMOST,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        );

        app.render_window();
        ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        log("初始化完成，进入主循环");
        // 其余初始化（任务栏注入 / 桌面格子 / 监控窗）等主循环跑起来后再做，主窗口立即可响应
        PostMessageW(hwnd, WM_APP_STARTUP, 0, 0);

        let mut msg: MSG = zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        let _ = mutex;
        app.glass.move_layered(app.x, app.y);
    }
}

fn main() {
    run();
}
