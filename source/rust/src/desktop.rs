#![allow(non_snake_case)]

use crate::win32::*;
use crate::glass::GlassRenderer;
use std::collections::{HashMap, HashSet};
use std::ffi::c_void;
use std::mem::{size_of, zeroed};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicIsize, AtomicPtr, AtomicU32, Ordering};
use std::sync::OnceLock;

const BOX_CLASS: &str = "FloatingToolsDeskBox";
const DICON_CLASS: &str = "FloatingToolsDeskIcon";
const MARQUEE_CLASS: &str = "FloatingToolsDeskMarquee";
const DRAG_CLASS: &str = "FloatingToolsDeskDrag";
const CFG_ENABLED: &str = "DESKORG";
const CFG_HIDE_ICONS: &str = "DESKORG_HIDE_ICONS";
const CFG_CLEAN_MENU: &str = "DESKORG_CLEAN_MENU";
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

const M_ORG_ENABLE: usize = 2000;
const M_ORG_NEW: usize = 2001;
const M_ORG_HIDE_ICONS: usize = 2003;
const M_ORG_TIDY: usize = 2004;
const M_ORG_CLEAN: usize = 2005;
const M_ORG_NEW_MAP: usize = 2006;
const M_ORG_HOTKEY: usize = 2007;
const M_AUTO_TIDY_0: usize = 2110;
const M_AUTO_TIDY_30: usize = 2111;
const M_AUTO_TIDY_60: usize = 2112;
const M_AUTO_TIDY_DAY: usize = 2113;

const CM_RENAME: usize = 3202;
const CM_REFRESH: usize = 3203;
const CM_DELETE_BOX: usize = 3204;
const CM_LOCK: usize = 3205;
const CM_SORT_MANUAL: usize = 3211;
const CM_SORT_NAME: usize = 3212;
const CM_SORT_TYPE: usize = 3213;
const CM_SORT_TIME: usize = 3214;
const CM_SORT_DIR: usize = 3215;
const CM_SORT_COUNT: usize = 3216;
const CM_SORT_RECENT: usize = 3217;
const CM_APPEAR_OP_LO: usize = 3240;
const CM_APPEAR_OP_STD: usize = 3241;
const CM_APPEAR_OP_HI: usize = 3242;
const CM_APPEAR_RF_LO: usize = 3243;
const CM_APPEAR_RF_STD: usize = 3244;
const CM_APPEAR_RF_HI: usize = 3245;
const CM_APPEAR_RAD_S: usize = 3246;
const CM_APPEAR_RAD_M: usize = 3247;
const CM_APPEAR_RAD_L: usize = 3248;
const CM_APPEAR_SHADOW: usize = 3249;
pub const HOTKEY_BOXES_ID: usize = 0x4B42;
const CM_SIZE_S: usize = 3221;
const CM_SIZE_M: usize = 3222;
const CM_SIZE_L: usize = 3223;
const CM_ADD_FILE: usize = 3206;
const CM_ADD_FOLDER: usize = 3207;
const CM_DEL_SELECTED: usize = 3208;
const CM_REMOVE_SELECTED: usize = 3209;
const CM_NEW_FOLDER: usize = 3210;
const CM_KIND_MANUAL: usize = 3230;
const CM_KIND_DIR: usize = 3231;
const CM_KIND_DOC: usize = 3232;
const CM_KIND_IMG: usize = 3233;
const CM_KIND_OTHER: usize = 3234;
const CM_KIND_COMBO: usize = 3237;
const CM_MAP_CHOOSE: usize = 3235;
const CM_MAP_UP: usize = 3236;
const RECYCLE_PATH: &str = "::{645FF040-5081-101B-9F08-00AA002F954E}";

fn is_recycle_path(path: &str) -> bool {
    path.eq_ignore_ascii_case(RECYCLE_PATH)
}

// ---------- 拖出到资源管理器（OLE CF_HDROP 数据对象） ----------
const E_NOTIMPL: i32 = 0x8000_4001u32 as i32;
const E_NOINTERFACE: i32 = 0x8000_4002u32 as i32;
const E_POINTER: i32 = 0x8000_4003u32 as i32;
const E_OUTOFMEMORY: i32 = 0x8007_000Eu32 as i32;
const DV_E_FORMATETC: i32 = 0x8004_0064u32 as i32;
const OLE_E_ADVISENOTSUPPORTED: i32 = 0x8004_0003u32 as i32;

#[repr(C)]
struct FormatEtc {
    cf_format: u16,
    ptd: *mut c_void,
    dw_aspect: u32,
    lindex: i32,
    tymed: u32,
}

#[repr(C)]
struct StgMedium {
    tymed: u32,
    u: *mut c_void,
    p_unk_for_release: *mut c_void,
}

#[repr(C)]
struct DropFiles {
    p_files: u32,
    pt_x: i32,
    pt_y: i32,
    f_nc: i32,
    f_wide: i32,
}

#[repr(C)]
struct DropDataObject {
    vtbl: *const IDataObjectVtbl,
    ref_count: u32,
    paths: Vec<String>,
}

#[repr(C)]
struct IDataObjectVtbl {
    query_interface: unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> i32,
    add_ref: unsafe extern "system" fn(*mut c_void) -> u32,
    release: unsafe extern "system" fn(*mut c_void) -> u32,
    get_data: unsafe extern "system" fn(*mut c_void, *const FormatEtc, *mut StgMedium) -> i32,
    get_data_here: unsafe extern "system" fn(*mut c_void, *const FormatEtc, *mut StgMedium) -> i32,
    query_get_data: unsafe extern "system" fn(*mut c_void, *const FormatEtc) -> i32,
    get_canonical_format_etc:
        unsafe extern "system" fn(*mut c_void, *const FormatEtc, *mut FormatEtc) -> i32,
    set_data: unsafe extern "system" fn(*mut c_void, *const FormatEtc, *const StgMedium, BOOL) -> i32,
    enum_format_etc: unsafe extern "system" fn(*mut c_void, u32, *mut *mut c_void) -> i32,
    d_advise: unsafe extern "system" fn(*mut c_void, *const FormatEtc, u32, *mut c_void, *mut u32) -> i32,
    d_unadvise: unsafe extern "system" fn(*mut c_void, u32) -> i32,
    enum_d_advise: unsafe extern "system" fn(*mut c_void, *mut *mut c_void) -> i32,
}

#[repr(C)]
struct DropEnumFormatEtc {
    vtbl: *const IEnumFormatEtcVtbl,
    ref_count: u32,
    index: u32,
}

#[repr(C)]
struct IEnumFormatEtcVtbl {
    query_interface: unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> i32,
    add_ref: unsafe extern "system" fn(*mut c_void) -> u32,
    release: unsafe extern "system" fn(*mut c_void) -> u32,
    next: unsafe extern "system" fn(*mut c_void, u32, *mut FormatEtc, *mut u32) -> i32,
    skip: unsafe extern "system" fn(*mut c_void, u32) -> i32,
    reset: unsafe extern "system" fn(*mut c_void) -> i32,
    clone: unsafe extern "system" fn(*mut c_void, *mut *mut c_void) -> i32,
}

#[repr(C)]
struct DropSource {
    vtbl: *const IDropSourceVtbl,
    ref_count: u32,
}

#[repr(C)]
struct IDropSourceVtbl {
    query_interface: unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> i32,
    add_ref: unsafe extern "system" fn(*mut c_void) -> u32,
    release: unsafe extern "system" fn(*mut c_void) -> u32,
    query_continue_drag: unsafe extern "system" fn(*mut c_void, BOOL, DWORD) -> i32,
    give_feedback: unsafe extern "system" fn(*mut c_void, DWORD) -> i32,
}

fn com_iid_is(riid: *const GUID, data1: u32) -> bool {
    if riid.is_null() {
        return false;
    }
    unsafe {
        let g = &*riid;
        g.data1 == data1
            && g.data2 == 0
            && g.data3 == 0
            && g.data4 == [0xC0, 0, 0, 0, 0, 0, 0, 0x46]
    }
}

unsafe extern "system" fn data_qi(
    this: *mut c_void,
    riid: *const GUID,
    ppv: *mut *mut c_void,
) -> i32 {
    if ppv.is_null() {
        return E_POINTER;
    }
    *ppv = null_mut();
    if com_iid_is(riid, 0) || com_iid_is(riid, 0x0000_010E) {
        *ppv = this;
        data_add_ref(this);
        0
    } else {
        E_NOINTERFACE
    }
}

unsafe extern "system" fn data_add_ref(this: *mut c_void) -> u32 {
    let o = &mut *(this as *mut DropDataObject);
    o.ref_count = o.ref_count.saturating_add(1);
    o.ref_count
}

unsafe extern "system" fn data_release(this: *mut c_void) -> u32 {
    let o = &mut *(this as *mut DropDataObject);
    if o.ref_count > 1 {
        o.ref_count -= 1;
        o.ref_count
    } else {
        let _ = Box::from_raw(this as *mut DropDataObject);
        0
    }
}

unsafe extern "system" fn data_get_data(
    this: *mut c_void,
    fmt: *const FormatEtc,
    medium: *mut StgMedium,
) -> i32 {
    if this.is_null() || fmt.is_null() || medium.is_null() {
        return E_POINTER;
    }
    let f = &*fmt;
    if f.cf_format != 15 || (f.tymed & 1) == 0 {
        return DV_E_FORMATETC;
    }
    let o = &*(this as *const DropDataObject);
    let mut size = 20usize + 2;
    for p in &o.paths {
        size += (p.encode_utf16().count() + 1) * 2;
    }
    let h = GlobalAlloc(0x0002, size);
    if h.is_null() {
        return E_OUTOFMEMORY;
    }
    let bits = GlobalLock(h) as *mut u8;
    if bits.is_null() {
        GlobalFree(h);
        return E_OUTOFMEMORY;
    }
    std::ptr::write_bytes(bits, 0, size);
    let df = bits as *mut DropFiles;
    (*df).p_files = 20;
    (*df).f_wide = 1;
    let mut off = 20usize;
    for p in &o.paths {
        for u in p.encode_utf16() {
            *(bits.add(off) as *mut u16) = u;
            off += 2;
        }
        off += 2;
    }
    GlobalUnlock(h);
    (*medium).tymed = 1;
    (*medium).u = h;
    (*medium).p_unk_for_release = null_mut();
    0
}

unsafe extern "system" fn data_get_data_here(
    _this: *mut c_void,
    _fmt: *const FormatEtc,
    _medium: *mut StgMedium,
) -> i32 {
    E_NOTIMPL
}

unsafe extern "system" fn data_query_get_data(
    _this: *mut c_void,
    fmt: *const FormatEtc,
) -> i32 {
    if fmt.is_null() {
        return E_POINTER;
    }
    let f = &*fmt;
    if f.cf_format == 15 && (f.tymed & 1) != 0 {
        0
    } else {
        DV_E_FORMATETC
    }
}

unsafe extern "system" fn data_get_canonical_format_etc(
    _this: *mut c_void,
    _fmt: *const FormatEtc,
    _out: *mut FormatEtc,
) -> i32 {
    E_NOTIMPL
}

unsafe extern "system" fn data_set_data(
    _this: *mut c_void,
    _fmt: *const FormatEtc,
    _medium: *const StgMedium,
    _release: BOOL,
) -> i32 {
    E_NOTIMPL
}

unsafe extern "system" fn data_enum_format_etc(
    _this: *mut c_void,
    direction: u32,
    ppenum: *mut *mut c_void,
) -> i32 {
    if ppenum.is_null() {
        return E_POINTER;
    }
    *ppenum = null_mut();
    if direction != 1 {
        return E_NOTIMPL;
    }
    let e = Box::into_raw(Box::new(DropEnumFormatEtc {
        vtbl: &ENUM_FORMAT_ETC_VTBL,
        ref_count: 1,
        index: 0,
    }));
    *ppenum = e as *mut c_void;
    0
}

unsafe extern "system" fn data_d_advise(
    _this: *mut c_void,
    _fmt: *const FormatEtc,
    _advf: u32,
    _sink: *mut c_void,
    _conn: *mut u32,
) -> i32 {
    OLE_E_ADVISENOTSUPPORTED
}

unsafe extern "system" fn data_d_unadvise(_this: *mut c_void, _conn: u32) -> i32 {
    OLE_E_ADVISENOTSUPPORTED
}

unsafe extern "system" fn data_enum_d_advise(
    _this: *mut c_void,
    _penum: *mut *mut c_void,
) -> i32 {
    OLE_E_ADVISENOTSUPPORTED
}

static DATA_OBJECT_VTBL: IDataObjectVtbl = IDataObjectVtbl {
    query_interface: data_qi,
    add_ref: data_add_ref,
    release: data_release,
    get_data: data_get_data,
    get_data_here: data_get_data_here,
    query_get_data: data_query_get_data,
    get_canonical_format_etc: data_get_canonical_format_etc,
    set_data: data_set_data,
    enum_format_etc: data_enum_format_etc,
    d_advise: data_d_advise,
    d_unadvise: data_d_unadvise,
    enum_d_advise: data_enum_d_advise,
};

unsafe extern "system" fn enum_qi(
    this: *mut c_void,
    riid: *const GUID,
    ppv: *mut *mut c_void,
) -> i32 {
    if ppv.is_null() {
        return E_POINTER;
    }
    *ppv = null_mut();
    if com_iid_is(riid, 0) || com_iid_is(riid, 0x0000_0103) {
        *ppv = this;
        enum_add_ref(this);
        0
    } else {
        E_NOINTERFACE
    }
}

unsafe extern "system" fn enum_add_ref(this: *mut c_void) -> u32 {
    let o = &mut *(this as *mut DropEnumFormatEtc);
    o.ref_count = o.ref_count.saturating_add(1);
    o.ref_count
}

unsafe extern "system" fn enum_release(this: *mut c_void) -> u32 {
    let o = &mut *(this as *mut DropEnumFormatEtc);
    if o.ref_count > 1 {
        o.ref_count -= 1;
        o.ref_count
    } else {
        let _ = Box::from_raw(this as *mut DropEnumFormatEtc);
        0
    }
}

unsafe extern "system" fn enum_next(
    this: *mut c_void,
    celt: u32,
    rgelt: *mut FormatEtc,
    fetched: *mut u32,
) -> i32 {
    if fetched.is_null() && celt > 1 {
        return E_POINTER;
    }
    if !fetched.is_null() {
        *fetched = 0;
    }
    if celt == 0 || rgelt.is_null() {
        return 0;
    }
    let o = &mut *(this as *mut DropEnumFormatEtc);
    if o.index >= 1 {
        return 1;
    }
    std::ptr::write(
        rgelt,
        FormatEtc {
            cf_format: 15,
            ptd: null_mut(),
            dw_aspect: 1,
            lindex: -1,
            tymed: 1,
        },
    );
    o.index = 1;
    if !fetched.is_null() {
        *fetched = 1;
    }
    if celt == 1 {
        0
    } else {
        1
    }
}

unsafe extern "system" fn enum_skip(this: *mut c_void, celt: u32) -> i32 {
    let o = &mut *(this as *mut DropEnumFormatEtc);
    o.index = (o.index + celt).min(1);
    if o.index >= 1 {
        0
    } else {
        1
    }
}

unsafe extern "system" fn enum_reset(this: *mut c_void) -> i32 {
    let o = &mut *(this as *mut DropEnumFormatEtc);
    o.index = 0;
    0
}

unsafe extern "system" fn enum_clone(this: *mut c_void, ppenum: *mut *mut c_void) -> i32 {
    if ppenum.is_null() {
        return E_POINTER;
    }
    *ppenum = null_mut();
    let o = &*(this as *const DropEnumFormatEtc);
    let e = Box::into_raw(Box::new(DropEnumFormatEtc {
        vtbl: &ENUM_FORMAT_ETC_VTBL,
        ref_count: 1,
        index: o.index,
    }));
    *ppenum = e as *mut c_void;
    0
}

static ENUM_FORMAT_ETC_VTBL: IEnumFormatEtcVtbl = IEnumFormatEtcVtbl {
    query_interface: enum_qi,
    add_ref: enum_add_ref,
    release: enum_release,
    next: enum_next,
    skip: enum_skip,
    reset: enum_reset,
    clone: enum_clone,
};

unsafe extern "system" fn src_qi(
    this: *mut c_void,
    riid: *const GUID,
    ppv: *mut *mut c_void,
) -> i32 {
    if ppv.is_null() {
        return E_POINTER;
    }
    *ppv = null_mut();
    if com_iid_is(riid, 0) || com_iid_is(riid, 0x0000_0121) {
        *ppv = this;
        src_add_ref(this);
        0
    } else {
        E_NOINTERFACE
    }
}

unsafe extern "system" fn src_add_ref(this: *mut c_void) -> u32 {
    let o = &mut *(this as *mut DropSource);
    o.ref_count = o.ref_count.saturating_add(1);
    o.ref_count
}

unsafe extern "system" fn src_release(this: *mut c_void) -> u32 {
    let o = &mut *(this as *mut DropSource);
    if o.ref_count > 1 {
        o.ref_count -= 1;
        o.ref_count
    } else {
        let _ = Box::from_raw(this as *mut DropSource);
        0
    }
}

unsafe extern "system" fn src_query_continue_drag(
    _this: *mut c_void,
    escape_pressed: BOOL,
    key_state: DWORD,
) -> i32 {
    if escape_pressed != 0 {
        return 0x0004_0101u32 as i32;
    }
    if (key_state & 0x0003) == 0 {
        return 0x0004_0100u32 as i32;
    }
    0
}

unsafe extern "system" fn src_give_feedback(_this: *mut c_void, _effect: DWORD) -> i32 {
    0x0004_0102u32 as i32
}

static DROP_SOURCE_VTBL: IDropSourceVtbl = IDropSourceVtbl {
    query_interface: src_qi,
    add_ref: src_add_ref,
    release: src_release,
    query_continue_drag: src_query_continue_drag,
    give_feedback: src_give_feedback,
};

unsafe fn drag_drop_paths(paths: &[String], effect: &mut u32) -> i32 {
    let data = Box::into_raw(Box::new(DropDataObject {
        vtbl: &DATA_OBJECT_VTBL,
        ref_count: 1,
        paths: paths.to_vec(),
    }));
    let src = Box::into_raw(Box::new(DropSource {
        vtbl: &DROP_SOURCE_VTBL,
        ref_count: 1,
    }));
    let hr = DoDragDrop(
        data as *mut c_void,
        src as *mut c_void,
        3,
        effect as *mut u32,
    );
    data_release(data as *mut c_void);
    src_release(src as *mut c_void);
    hr
}

unsafe fn local_class_name(hwnd: HWND) -> String {
    if hwnd.is_null() {
        return String::new();
    }
    let mut buf = [0u16; 128];
    let n = GetClassNameW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
    if n <= 0 {
        return String::new();
    }
    String::from_utf16_lossy(&buf[..n as usize])
}

const DICON_W_DIP: f64 = 80.0;
const DICON_H_DIP: f64 = 84.0;
const DICON_ICON_DIP: f64 = 48.0;
const DICON_MARGIN_DIP: f64 = 8.0;
const DT_CALCRECT: UINT = 0x0000_0400;

const TITLE_H_DIP: f64 = 36.0;
const PAD_DIP: f64 = 14.0;
const CELL_W_DIP: f64 = 92.0;
const CELL_H_DIP: f64 = 106.0;
const ICON_DIP: f64 = 46.0;
const MIN_W_DIP: f64 = 250.0;
const MIN_H_DIP: f64 = 160.0;
const DEFAULT_W_DIP: f64 = 400.0;
const DEFAULT_H_DIP: f64 = 320.0;
const GAP_DIP: f64 = 10.0;
const SNAP_DIP: f64 = 12.0;
const EDGE_DIP: f64 = 14.0;
const RESIZE_DIP: f64 = 20.0;
const SEL_FLASH_MS: u64 = 2000;
const AUTO_NOTICE_MS: u64 = 1200;

const COL_TITLE: u32 = 0xEEF3FF;
const COL_LABEL: u32 = 0xD8E0F2;
const COL_HINT: u32 = 0x9AA6C0;
const COL_LINE: u32 = 0x3A4560;
const COL_SCROLL: u32 = 0x55627F;
const COL_GRIP: u32 = 0x6F7C99;

fn icon_dip_for_size(size: u8) -> f64 {
    match size {
        0 => 34.0,
        2 => 62.0,
        _ => ICON_DIP,
    }
}

fn cell_dip_for_size(size: u8) -> (f64, f64) {
    match size {
        0 => (74.0, 88.0),
        2 => (116.0, 138.0),
        _ => (CELL_W_DIP, CELL_H_DIP),
    }
}

const GROUP_TABS: [(&str, f64); 3] = [("文档", 60.0), ("程序/脚本", 92.0), ("其他", 60.0)];
const TAB_GAP_DIP: f64 = 6.0;
const TAB_ANIM_TIMER: usize = 0x51;
const RENAME_TIMER_BOX: usize = 0x52;
const RENAME_TIMER_ITEM_BASE: usize = 0x1000;

const DOC_EXTS: &[&str] = &[
    "pdf", "doc", "docx", "xls", "xlsx", "ppt", "pptx", "txt", "md", "rtf", "wps", "csv",
    "odt", "ods", "odp", "epub", "pub", "one", "vsdx", "xmind", "html", "htm",
];
const SCRIPT_EXTS: &[&str] = &[
    "exe", "bat", "cmd", "ps1", "psm1", "vbs", "vbe", "js", "jse", "wsf", "wsh", "msi",
    "com", "scr", "reg", "ahk", "py", "sh", "bash", "jar", "ico", "lnk", "url",
];

fn classify_desktop_path(path: &str) -> u8 {
    let p = Path::new(path);
    if p.is_dir() {
        return 1;
    }
    let ext = p
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_lowercase())
        .unwrap_or_default();
    if DOC_EXTS.contains(&ext.as_str()) {
        2
    } else if SCRIPT_EXTS.contains(&ext.as_str()) {
        7
    } else {
        4
    }
}

fn is_junk_item_name(path: &str) -> bool {
    let name = Path::new(path)
        .file_name()
        .and_then(|s| s.to_str())
        .map(|s| s.to_lowercase())
        .unwrap_or_default();
    name == "desktop.ini" || name.starts_with("~$") || name.starts_with('.')
}

fn auto_kind_title(kind: u8) -> &'static str {
    match kind {
        1 => "文件夹",
        2 => "文档",
        3 => "图片",
        4 => "其他",
        _ => "桌面格子",
    }
}

struct BoxItem {
    path: String,
    name: String,
    icon: Vec<u8>,
    pinned: bool,
    added_at: u64,
    disp_name: String,
    disp_w: i32,
}

struct BoxState {
    hwnd: HWND,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    title: String,
    items: Vec<BoxItem>,
    locked: bool,
    sort_mode: u8, // 0 手动 1 名称 2 类型 3 修改时间 4 打开次数 5 最近点击
    sort_desc: bool,
    arranged: bool, // 用户手动拖拽排过序（优先于按添加时间排序）
    icon_size: u8, // 0 小 1 中 2 大
    kind: u8,      // 0 手动 1 文件夹 2 文档 3 图片 4 其他 5 综合(文档/图片/其他切换) 6 映射目录
    group: u8,     // kind==5 时当前分组：0 文档 1 脚本程序 2 其他
    tab_order: [u8; 3], // 综合格标签显示顺序（可长按拖动调整）
    tab_anim_x: [f32; 3], // 各分组标签动画中的左侧 x（按组 id，client 像素）
    tab_anim_init: bool,
    tab_dragging: bool,
    tab_drag_group: u8,
    tab_drag_grab: i32,
    tab_anim_last_ms: u64,
    drag_start_ms: u64,
    map_root: String, // 映射目录根
    map_sub: String,  // 映射目录当前子目录（内存态，不持久化）
    scroll: i32,
    scroll_show_until: u64,
    grip_hover: bool,
    hover: Option<usize>,
    multi_sel: Vec<String>,
    sel_anchor: Option<usize>,
    sel_flash_until: u64,
    extra_items: Vec<String>,
    pin_paths: Vec<String>,
    notice_start: u64,
    drop_target: Option<usize>,
    drop_box_hover: bool,
    browse: Option<BoxBrowse>,
    marquee: Option<BoxMarquee>,
    drag_mode: u8, // 0 none, 1 move, 2 resize, 3 item drag, 4 tab drag, 5 item click pending, 6 marquee
    drag_off: (i32, i32),
    drag_from: usize,
    resize_cursor: (i32, i32),
    resize_size: (i32, i32),
    glass: GlassRenderer,
    last_render: u64,
}

#[derive(Clone)]
enum EditTarget {
    BoxTitle(usize),
    BoxItem(usize, usize),
    DIcon(String),
}

struct EditState {
    hwnd: HWND,
    target: EditTarget,
    old_proc: isize,
}

struct DIconWin {
    hwnd: HWND,
    path: String,
    name: String,
    icon: Vec<u8>,
    icon_sz: i32,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    drag: bool,
    moved: bool,
    hover: bool,
    drag_off: (i32, i32),
    drag_from: (i32, i32),
    drag_cell: (i32, i32),
}

struct MarqueeState {
    anchor: (i32, i32),
    moved: bool,
    add: bool,
    base: HashSet<String>,
}

struct BoxMarquee {
    anchor: (i32, i32),
    moved: bool,
    add: bool,
    base: Vec<String>,
}

struct BoxBrowse {
    root: String,
    cur: String,
    saved_items: Vec<BoxItem>,
    saved_scroll: i32,
    saved_group: u8,
    saved_multi_sel: Vec<String>,
    saved_sel_anchor: Option<usize>,
    saved_hover: Option<usize>,
}

struct Manager {
    scale: f64,
    dpi: u32,
    hinst: HINSTANCE,
    boxes: Vec<BoxState>,
    enabled: bool,
    hide_icons: bool,
    font_title: HFONT,
    font_label: HFONT,
    font_hint: HFONT,
    font_edit: HFONT,
    cur_arrow: HCURSOR,
    cur_hand: HCURSOR,
    cur_move: HCURSOR,
    cur_diag: HCURSOR,
    edit: Option<EditState>,
    registered: bool,
    last_auto_sync: u64,
    watch_handles: Vec<HANDLE>,
    clean_menu: bool,
    hidden_paths: HashSet<String>,
    unboxed: HashSet<String>,
    last_hide_sig: u64,
    dicon_wins: Vec<DIconWin>,
    dicon_manual: HashMap<String, i32>,
    dicon_font: HFONT,
    dicon_manual_loaded: bool,
    dicon_sig: u64,
    dicon_sel: HashSet<String>,
    dicon_sel_anchor: Option<String>,
    dicon_drag_group: Vec<(usize, i32, i32)>,
    marquee: Option<MarqueeState>,
    marquee_hwnd: HWND,
    mouse_hook: HANDLE,
    label_line_h: i32,
    panel_opacity: f32,
    panel_refract: f32,
    box_radius_dip: f64,
    text_shadow: bool,
    auto_tidy_minutes: u32,
    last_auto_tidy: u64,
    hotkey_on: bool,
    boxes_hidden: bool,
    open_stats: HashMap<String, (u32, u64)>,
    drag_path: String,
    known_desktop: HashSet<String>,
    pending_new: Vec<String>,
    drag_hwnd: HWND,
    drag_ghost_w: i32,
    drag_ghost_h: i32,
    last_fg: HWND,
    refresh_boxes_at: u64,
    last_zorder_check: u64,
}

#[repr(C)]
struct CMInvokeCommandInfoEx {
    cbSize: u32,
    fMask: u32,
    hwnd: HWND,
    lpVerb: *const i8,
    lpParameters: *const i8,
    lpDirectory: *const i8,
    nShow: i32,
    dwHotKey: u32,
    hIcon: HANDLE,
    lpTitle: *const i8,
    lpVerbW: *const u16,
    lpParametersW: *const u16,
    lpDirectoryW: *const u16,
    lpTitleW: *const u16,
    ptInvoke: POINT,
}

const WM_INITMENUPOPUP: UINT = 0x0117;
const WM_DRAWITEM: UINT = 0x002B;
const WM_MEASUREITEM: UINT = 0x002C;
const WM_MENUCHAR: UINT = 0x0120;
const CMF_EXPLORE: u32 = 0x0000_0004;
const MF_BYPOSITION: UINT = 0x0000_0400;
const CMIC_MASK_UNICODE: u32 = 0x0000_4000;
const CMIC_MASK_PTINVOKE: u32 = 0x2000_0000;

static MENU_CTX2: AtomicPtr<c_void> = AtomicPtr::new(null_mut());
static MENU_OWNER_OLD: AtomicIsize = AtomicIsize::new(0);

unsafe extern "system" fn shell_menu_hook_wndproc(
    hwnd: HWND,
    msg: UINT,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let ctx = MENU_CTX2.load(Ordering::Relaxed);
    if !ctx.is_null()
        && matches!(msg, WM_INITMENUPOPUP | WM_DRAWITEM | WM_MEASUREITEM | WM_MENUCHAR)
    {
        let vtbl = *(ctx as *mut *const usize);
        let f: extern "system" fn(*mut c_void, UINT, WPARAM, LPARAM) -> i32 =
            std::mem::transmute(*vtbl.add(6));
        if f(ctx, msg, wparam, lparam) >= 0 {
            return 0;
        }
    }
    let old = MENU_OWNER_OLD.load(Ordering::Relaxed);
    if old != 0 {
        let f: extern "system" fn(HWND, UINT, WPARAM, LPARAM) -> LRESULT =
            std::mem::transmute(old);
        f(hwnd, msg, wparam, lparam)
    } else {
        DefWindowProcW(hwnd, msg, wparam, lparam)
    }
}

static MANAGER: AtomicPtr<Manager> = AtomicPtr::new(null_mut());

#[repr(C)]
struct DeskMenuShared {
    version: u32,
    enabled: u32,
    hide_icons: u32,
    org_enabled: u32,
    pid: u32,
}

static DM_VIEW: AtomicPtr<DeskMenuShared> = AtomicPtr::new(null_mut());

/// 把桌面右键净化菜单的开关状态发布到共享内存（explorer 内的钩子 DLL 读取）
pub unsafe fn publish_desktop_menu_state() {
    let mut view = DM_VIEW.load(Ordering::Relaxed);
    if view.is_null() {
        let name = wide("Local\\FloatingToolsDesktopMenuState");
        let map = CreateFileMappingW(
            INVALID_HANDLE_VALUE,
            null_mut(),
            PAGE_READWRITE,
            0,
            64,
            name.as_ptr(),
        );
        if map.is_null() {
            return;
        }
        let v = MapViewOfFile(map, FILE_MAP_ALL_ACCESS, 0, 0, 64) as *mut DeskMenuShared;
        if v.is_null() {
            CloseHandle(map);
            return;
        }
        DM_VIEW.store(v, Ordering::Relaxed);
        view = v;
    }
    if let Some(m) = mgr() {
        let effective = m.clean_menu && m.enabled;
        (*view).enabled = if effective { 1 } else { 0 };
        (*view).hide_icons = if m.hide_icons { 1 } else { 0 };
        (*view).org_enabled = if m.enabled { 1 } else { 0 };
        (*view).pid = GetCurrentProcessId();
        std::sync::atomic::fence(Ordering::SeqCst);
        (*view).version = 1;
    } else {
        (*view).enabled = 0;
        (*view).version = 1;
    }
}

pub fn desktop_cmd_message() -> UINT {
    static MSG: AtomicU32 = AtomicU32::new(0);
    let mut v = MSG.load(Ordering::Relaxed);
    if v == 0 {
        unsafe {
            v = RegisterWindowMessageW(wide("FloatingToolsDesktopCmd").as_ptr());
        }
        if v != 0 {
            MSG.store(v, Ordering::Relaxed);
        }
    }
    v
}

/// 处理来自 explorer 内桌面右键净化菜单的命令（1 一键整理 / 2 新建格子 / 4 隐藏图标）
pub fn handle_desktop_ctx_cmd(code: usize) -> bool {
    if code == 5 {
        unsafe {
            crate::write_cfg_flag(CFG_ENABLED, false);
            set_enabled(false);
            crate::write_cfg_flag(CFG_HIDE_ICONS, false);
            set_hide_icons(false);
            crate::log("退出桌面整理（桌面右键）");
        }
        return true;
    }
    if code == 7 {
        unsafe {
            crate::write_cfg_flag(CFG_ENABLED, true);
            set_enabled(false);
            set_enabled(true);
            if let Some(m) = mgr() {
                m.last_auto_tidy = GetTickCount64();
            }
            crate::log("重启桌面整理（桌面右键）");
        }
        return true;
    }
    let org = match code {
        1 => M_ORG_TIDY,
        2 => M_ORG_NEW,
        4 => M_ORG_HIDE_ICONS,
        6 => M_ORG_NEW_MAP,
        _ => return false,
    };
    handle_menu_command(org)
}

impl Manager {
    fn px(&self, dip: f64) -> i32 {
        crate::px(dip, self.scale)
    }
    fn gap(&self) -> i32 {
        self.px(GAP_DIP)
    }
    fn snap(&self) -> i32 {
        self.px(SNAP_DIP).max(1)
    }
    fn edge(&self) -> i32 {
        self.px(EDGE_DIP)
    }
    /// 未启用状态下从其他入口（新建格子/一键整理）一键开启时的统一初始化
    unsafe fn enable_core(&mut self) {
        self.create_all();
        self.rebuild_watches();
        self.sync_auto_boxes();
        self.known_desktop = collect_desktop_paths()
            .iter()
            .map(|p| p.to_lowercase())
            .collect();
        self.refresh_all_zorder();
        set_desktop_icons_visible(false);
        self.last_hide_sig = self.hidden_sig();
        self.refresh_dicons();
        apply_hotkey();
        publish_desktop_menu_state();
    }
}

fn encode_b64(s: &str) -> String {
    crate::base64_encode(s.as_bytes())
}

fn decode_b64(s: &str) -> Option<String> {
    let data = s.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(data.len() * 3 / 4);
    let val = |c: u8| -> Option<u32> {
        match c {
            b'A'..=b'Z' => Some((c - b'A') as u32),
            b'a'..=b'z' => Some((c - b'a' + 26) as u32),
            b'0'..=b'9' => Some((c - b'0' + 52) as u32),
            b'+' => Some(62),
            b'/' => Some(63),
            _ => None,
        }
    };
    let mut acc: u32 = 0;
    let mut bits: u32 = 0;
    for &c in data {
        if c == b'=' {
            break;
        }
        let v = val(c)?;
        acc = (acc << 6) | v;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push(((acc >> bits) & 0xFF) as u8);
        }
    }
    String::from_utf8(out).ok()
}

fn boxes_file() -> PathBuf {
    crate::exe_dir().join("玻璃小组件.boxes")
}

fn basename(path: &str) -> String {
    Path::new(path)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or(path)
        .to_string()
}

fn item_type_key(path: &str) -> String {
    let p = Path::new(path);
    if p.is_dir() {
        return "0folder".to_string();
    }
    p.extension()
        .and_then(|s| s.to_str())
        .map(|s| s.to_lowercase())
        .unwrap_or_default()
}

fn item_add_time(path: &str) -> u64 {
    std::fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// 两行内自适应换行/截断（按字符宽度、优先在空格/-/_/./ 处断行，超出两行末尾加 …）
unsafe fn fit_label_two_lines(font: HFONT, name: &str, max_w: i32) -> String {
    if name.is_empty() || max_w <= 0 {
        return name.to_string();
    }
    let screen = GetDC(null_mut());
    if screen.is_null() {
        return name.to_string();
    }
    let dc = CreateCompatibleDC(screen);
    ReleaseDC(null_mut(), screen);
    if dc.is_null() {
        return name.to_string();
    }
    let old = SelectObject(dc, font);
    let measure = |text: &str| -> i32 {
        let ws: Vec<u16> = text.encode_utf16().collect();
        if ws.is_empty() {
            return 0;
        }
        let mut sz = SIZE { cx: 0, cy: 0 };
        GetTextExtentPoint32W(dc, ws.as_ptr(), ws.len() as i32, &mut sz);
        sz.cx
    };
    let mut lines: Vec<String> = Vec::new();
    let mut cur = String::new();
    let mut cur_w = 0i32;
    for ch in name.chars() {
        if ch == '\n' {
            lines.push(cur.clone());
            cur.clear();
            cur_w = 0;
            continue;
        }
        let mut cb = [0u16; 2];
        let n = ch.encode_utf16(&mut cb).len();
        let mut sz = SIZE { cx: 0, cy: 0 };
        GetTextExtentPoint32W(dc, cb.as_ptr(), n as i32, &mut sz);
        if cur_w + sz.cx > max_w && !cur.is_empty() {
            let mut split = None;
            for (bi, bch) in cur.char_indices().rev() {
                if matches!(bch, '-' | '_' | '.' | ' ' | '/') && bi > 0 {
                    split = Some(bi + bch.len_utf8());
                    break;
                }
            }
            if let Some(sp) = split {
                let rest = cur[sp..].to_string();
                cur.truncate(sp);
                while cur.ends_with(' ') {
                    cur.pop();
                }
                cur_w = measure(&cur);
                lines.push(cur.clone());
                cur = rest;
                cur_w = measure(&cur);
            } else {
                lines.push(cur.clone());
                cur.clear();
                cur_w = 0;
            }
        }
        cur.push(ch);
        cur_w += sz.cx;
    }
    if !cur.is_empty() {
        lines.push(cur);
    }
    SelectObject(dc, old);
    DeleteDC(dc);
    if lines.len() <= 2 {
        return lines.join("\n");
    }
    let mut second = lines[1].clone();
    while !second.is_empty() && measure(&format!("{}…", second)) > max_w {
        second.pop();
    }
    let first = lines[0].clone();
    if measure(&format!("{}…", second)) > max_w {
        second = "…".to_string();
    }
    format!("{}\n{}…", first, second)
}

unsafe fn fit_dicon_label(font: HFONT, name: &str, max_w: i32) -> String {
    fit_label_two_lines(font, name, max_w)
}

fn item_created_time(path: &str) -> u64 {
    std::fs::metadata(path)
        .and_then(|m| m.created())
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or_else(|| item_mtime(path))
}

fn item_mtime(path: &str) -> u64 {
    std::fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

unsafe fn sh_get_image_list() -> Option<unsafe extern "system" fn(i32, *const GUID, *mut *mut c_void) -> i32> {
    static PTR: OnceLock<usize> = OnceLock::new();
    let p = *PTR.get_or_init(|| {
        let shell = GetModuleHandleW(wide("shell32.dll").as_ptr());
        if shell.is_null() {
            return 0;
        }
        GetProcAddress(shell, b"SHGetImageList\0".as_ptr()) as usize
    });
    if p == 0 {
        None
    } else {
        Some(std::mem::transmute(p))
    }
}

unsafe fn rasterize_icon(hicon: HICON, sz: i32) -> Vec<u8> {
    if hicon.is_null() || sz <= 0 {
        return Vec::new();
    }
    let screen = GetDC(null_mut());
    if screen.is_null() {
        return Vec::new();
    }
    let dc = CreateCompatibleDC(screen);
    if dc.is_null() {
        ReleaseDC(null_mut(), screen);
        return Vec::new();
    }
    let mut bi = BITMAPINFOHEADER {
        biSize: size_of::<BITMAPINFOHEADER>() as u32,
        biWidth: sz,
        biHeight: -sz,
        biPlanes: 1,
        biBitCount: 32,
        biCompression: 0,
        biSizeImage: 0,
        biXPelsPerMeter: 0,
        biYPelsPerMeter: 0,
        biClrUsed: 0,
        biClrImportant: 0,
    };
    let mut bits: *mut c_void = null_mut();
    let bmp = CreateDIBSection(dc, &bi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
    if bmp.is_null() || bits.is_null() {
        DeleteDC(dc);
        ReleaseDC(null_mut(), screen);
        return Vec::new();
    }
    let old = SelectObject(dc, bmp);
    DrawIconEx(dc, 0, 0, hicon, sz, sz, 0, null_mut(), DI_NORMAL);
    let mut out = vec![0u8; (sz * sz * 4) as usize];
    std::ptr::copy_nonoverlapping(bits as *const u8, out.as_mut_ptr(), out.len());
    SelectObject(dc, old);
    DeleteObject(bmp);
    DeleteDC(dc);
    ReleaseDC(null_mut(), screen);
    out
}

unsafe fn resolve_lnk_info(path: &str) -> (Option<String>, Option<(String, i32)>) {
    let clsid_shelllink = GUID {
        data1: 0x00021401,
        data2: 0,
        data3: 0,
        data4: [0xC0, 0, 0, 0, 0, 0, 0, 0x46],
    };
    let iid_ishelllinkw = GUID {
        data1: 0x000214F9,
        data2: 0,
        data3: 0,
        data4: [0xC0, 0, 0, 0, 0, 0, 0, 0x46],
    };
    let iid_ipersistfile = GUID {
        data1: 0x0000010B,
        data2: 0,
        data3: 0,
        data4: [0xC0, 0, 0, 0, 0, 0, 0, 0x46],
    };
    let init_hr = CoInitializeEx(null_mut(), 0x2);
    let mut sl: *mut c_void = null_mut();
    let hr = CoCreateInstance(
        &clsid_shelllink,
        null_mut(),
        1,
        &iid_ishelllinkw,
        &mut sl,
    );
    let mut result: Option<String> = None;
    let mut iconloc: Option<(String, i32)> = None;
    if hr >= 0 && !sl.is_null() {
        let vtbl = *(sl as *mut *const usize);
        let qi: extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> i32 =
            std::mem::transmute(*vtbl);
        let mut pf: *mut c_void = null_mut();
        let hr2 = qi(sl, &iid_ipersistfile, &mut pf);
        if hr2 >= 0 && !pf.is_null() {
            let pfvtbl = *(pf as *mut *const usize);
            let load: extern "system" fn(*mut c_void, *const u16, u32) -> i32 =
                std::mem::transmute(*pfvtbl.add(5));
            let wp = wide(path);
            if load(pf, wp.as_ptr(), 0) >= 0 {
                let getpath: extern "system" fn(
                    *mut c_void,
                    *mut u16,
                    i32,
                    *mut c_void,
                    u32,
                ) -> i32 = std::mem::transmute(*vtbl.add(3));
                let mut buf = vec![0u16; 1024];
                if getpath(sl, buf.as_mut_ptr(), buf.len() as i32, null_mut(), 0) >= 0 {
                    let len = buf.iter().position(|&c| c == 0).unwrap_or(0);
                    if len > 0 {
                        result = Some(String::from_utf16_lossy(&buf[..len]));
                    }
                }
                let geticon: extern "system" fn(*mut c_void, *mut u16, i32, *mut i32) -> i32 =
                    std::mem::transmute(*vtbl.add(16));
                let mut ibuf = vec![0u16; 1024];
                let mut iidx: i32 = 0;
                if geticon(sl, ibuf.as_mut_ptr(), ibuf.len() as i32, &mut iidx) >= 0 {
                    let len = ibuf.iter().position(|&c| c == 0).unwrap_or(0);
                    if len > 0 {
                        iconloc = Some((String::from_utf16_lossy(&ibuf[..len]), iidx));
                    }
                }
            }
            let rel: extern "system" fn(*mut c_void) -> u32 =
                std::mem::transmute(*pfvtbl.add(2));
            rel(pf);
        }
        let relsl: extern "system" fn(*mut c_void) -> u32 =
            std::mem::transmute(*vtbl.add(2));
        relsl(sl);
    }
    if init_hr == 0 {
        CoUninitialize();
    }
    (
        result.filter(|t| Path::new(t).exists()),
        iconloc.filter(|(p, _)| !p.is_empty() && Path::new(p).exists()),
    )
}

unsafe fn extract_icon_file(path: &str, idx: i32, icon_sz: i32) -> HICON {
    let wp = wide(path);
    let mut large: HICON = null_mut();
    let mut small: HICON = null_mut();
    let sz = icon_sz.max(1) as u32;
    let hr = SHDefExtractIconW(wp.as_ptr(), idx, 0, &mut large, &mut small, sz | (sz << 16));
    if !small.is_null() {
        DestroyIcon(small);
    }
    if hr >= 0 && !large.is_null() {
        return large;
    }
    if !large.is_null() {
        DestroyIcon(large);
    }
    let mut l2: HICON = null_mut();
    let n = ExtractIconExW(wp.as_ptr(), idx, &mut l2, null_mut(), 1);
    if n > 0 && !l2.is_null() {
        l2
    } else {
        null_mut()
    }
}

fn is_thumbnail_ext(path: &str) -> bool {
    let ext = Path::new(path)
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_lowercase())
        .unwrap_or_default();
    matches!(
        ext.as_str(),
        "jpg" | "jpeg" | "png" | "bmp" | "gif" | "webp" | "tif" | "tiff" | "mp4" | "mkv" | "mov" | "avi" | "wmv" | "pdf"
    )
}

unsafe fn load_thumbnail(path: &str, icon_sz: i32) -> Option<Vec<u8>> {
    if icon_sz <= 0 {
        return None;
    }
    let wp = wide(path);
    let iid = GUID {
        data1: 0xbcc18b79,
        data2: 0xba16,
        data3: 0x442f,
        data4: [0x80, 0xc4, 0x8a, 0x59, 0xc3, 0x0c, 0x46, 0x3b],
    };
    let mut obj: *mut c_void = null_mut();
    let hr = SHCreateItemFromParsingName(wp.as_ptr(), null_mut(), &iid, &mut obj);
    if hr < 0 || obj.is_null() {
        return None;
    }
    let vtbl = *(obj as *mut *const usize);
    let getimg: extern "system" fn(*mut c_void, SIZE, u32, *mut HBITMAP) -> i32 =
        std::mem::transmute(*vtbl.add(3));
    let mut hbmp: HBITMAP = null_mut();
    let want = SIZE { cx: icon_sz, cy: icon_sz };
    let hr2 = getimg(obj, want, SIIGBF_THUMBNAILONLY, &mut hbmp);
    let rel: extern "system" fn(*mut c_void) -> u32 = std::mem::transmute(*vtbl.add(2));
    rel(obj);
    if hr2 < 0 || hbmp.is_null() {
        return None;
    }
    let mut bm: BITMAP = zeroed();
    let got = GetObjectW(hbmp as HGDIOBJ, size_of::<BITMAP>() as i32, &mut bm as *mut BITMAP as *mut c_void);
    if got == 0 || bm.bmWidth <= 0 || bm.bmHeight <= 0 {
        DeleteObject(hbmp as HGDIOBJ);
        return None;
    }
    let (bw, bh) = (bm.bmWidth, bm.bmHeight);
    let screen = GetDC(null_mut());
    let dc = CreateCompatibleDC(screen);
    let mut bi = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: bw,
            biHeight: -bh,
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
    let mut bits = vec![0u8; (bw * bh * 4) as usize];
    let lines = GetDIBits(
        dc,
        hbmp,
        0,
        bh as u32,
        bits.as_mut_ptr() as *mut c_void,
        &mut bi,
        0,
    );
    DeleteDC(dc);
    ReleaseDC(null_mut(), screen);
    DeleteObject(hbmp as HGDIOBJ);
    if lines == 0 {
        return None;
    }
    let any_alpha = bits.chunks_exact(4).any(|c| c[3] != 0);
    if !any_alpha {
        for c in bits.chunks_exact_mut(4) {
            if c[0] != 0 || c[1] != 0 || c[2] != 0 {
                c[3] = 255;
            }
        }
    }
    if bw == icon_sz && bh == icon_sz {
        return Some(bits);
    }
    let mut out = vec![0u8; (icon_sz * icon_sz * 4) as usize];
    for y in 0..icon_sz {
        for x in 0..icon_sz {
            let sx = (x as i64 * bw as i64 / icon_sz as i64) as usize;
            let sy = (y as i64 * bh as i64 / icon_sz as i64) as usize;
            let si = (sy * bw as usize + sx) * 4;
            let di = ((y * icon_sz + x) * 4) as usize;
            out[di..di + 4].copy_from_slice(&bits[si..si + 4]);
        }
    }
    Some(out)
}

unsafe fn load_item_icon(path: &str, icon_sz: i32) -> (String, Vec<u8>) {
    let wp_orig = wide(path);
    let mut name = basename(path);
    let mut sfi_dn: SHFILEINFOW = zeroed();
    let ok_dn = SHGetFileInfoW(
        wp_orig.as_ptr(),
        0,
        &mut sfi_dn,
        size_of::<SHFILEINFOW>() as UINT,
        SHGFI_DISPLAYNAME,
    );
    if ok_dn != 0 {
        let n = sfi_dn
            .szDisplayName
            .iter()
            .position(|&c| c == 0)
            .unwrap_or(sfi_dn.szDisplayName.len());
        if n > 0 {
            name = String::from_utf16_lossy(&sfi_dn.szDisplayName[..n]);
        }
    }
    if is_thumbnail_ext(path) && Path::new(path).is_file() {
        if let Some(thumb) = load_thumbnail(path, icon_sz) {
            return (name, thumb);
        }
    }
    // 快捷方式：优先用 IconLocation（logo.ico / MSI 图标索引），其次目标程序图标，最后直接解析 .lnk
    let mut icon_path = path.to_string();
    let mut explicit_icon: Option<(String, i32)> = None;
    if path.to_lowercase().ends_with(".lnk") {
        let (target, iconloc) = resolve_lnk_info(path);
        if let Some((ip, idx)) = iconloc {
            explicit_icon = Some((ip, idx));
        } else if let Some(t) = target {
            if !t.to_lowercase().ends_with(".lnk") {
                icon_path = t;
            }
        }
    }
    let mut icon: HICON = null_mut();
    if let Some((ip, idx)) = explicit_icon.as_ref() {
        icon = extract_icon_file(ip, *idx, icon_sz);
    }
    let wp = wide(&icon_path);
    if icon.is_null() {
        let mut sfi: SHFILEINFOW = zeroed();
        let ok = SHGetFileInfoW(
            wp.as_ptr(),
            0,
            &mut sfi,
            size_of::<SHFILEINFOW>() as UINT,
            SHGFI_SYSICONINDEX,
        );
        if ok != 0 {
            if let Some(get_list) = sh_get_image_list() {
                let iid = GUID {
                    data1: 0x46EB5926,
                    data2: 0x582E,
                    data3: 0x4017,
                    data4: [0x9F, 0xDF, 0xE8, 0x99, 0x8D, 0xAA, 0x09, 0x50],
                };
                let mut himl: *mut c_void = null_mut();
                let hr = get_list(SHIL_JUMBO, &iid, &mut himl);
                if hr >= 0 && !himl.is_null() {
                    icon = ImageList_GetIcon(himl, sfi.iIcon, ILD_TRANSPARENT);
                }
            }
        }
    }
    if icon.is_null() {
        let mut sfi2: SHFILEINFOW = zeroed();
        let ok2 = SHGetFileInfoW(
            wp.as_ptr(),
            0,
            &mut sfi2,
            size_of::<SHFILEINFOW>() as UINT,
            SHGFI_ICON | SHGFI_LARGEICON,
        );
        if ok2 != 0 {
            icon = sfi2.hIcon;
        }
    }
    let pixels = if !icon.is_null() {
        let p = rasterize_icon(icon, icon_sz);
        DestroyIcon(icon);
        p
    } else {
        Vec::new()
    };
    (name, pixels)
}

/// 并行预取图标（Shell 取图标/缩略图在开机时很慢，多线程分摊耗时；结果按小写路径索引）
fn load_icons_parallel(paths: &[String], icon_px: i32) -> HashMap<String, (String, Vec<u8>)> {
    let mut map: HashMap<String, (String, Vec<u8>)> = HashMap::new();
    if paths.is_empty() {
        return map;
    }
    let workers = std::thread::available_parallelism()
        .map(|v| v.get())
        .unwrap_or(4)
        .clamp(1, 4)
        .min(paths.len());
    let chunk = (paths.len() + workers - 1) / workers;
    let results: Vec<std::sync::Mutex<Vec<(String, (String, Vec<u8>))>>> =
        (0..workers).map(|_| std::sync::Mutex::new(Vec::new())).collect();
    std::thread::scope(|sc| {
        for (wi, slot) in results.iter().enumerate() {
            let start = wi * chunk;
            let end = ((wi + 1) * chunk).min(paths.len());
            if start >= end {
                continue;
            }
            sc.spawn(move || {
                unsafe {
                    let hr = CoInitializeEx(null_mut(), 0x2);
                    let mut local = Vec::with_capacity(end - start);
                    for p in &paths[start..end] {
                        let loaded = load_item_icon(p, icon_px);
                        local.push((p.to_lowercase(), loaded));
                    }
                    *slot.lock().unwrap() = local;
                    if hr >= 0 {
                        CoUninitialize();
                    }
                }
            });
        }
    });
    for slot in results {
        for (k, v) in slot.into_inner().unwrap() {
            map.insert(k, v);
        }
    }
    map
}

unsafe fn load_recycle_icon(icon_sz: i32) -> (String, Vec<u8>) {
    let name = "回收站".to_string();
    let mut pidl: *mut c_void = null_mut();
    let hr = SHGetSpecialFolderLocation(null_mut(), CSIDL_BITBUCKET, &mut pidl);
    if hr < 0 || pidl.is_null() {
        return (name, Vec::new());
    }
    let mut sfi: SHFILEINFOW = zeroed();
    let ok = SHGetFileInfoW(
        pidl as *const u16,
        0,
        &mut sfi,
        size_of::<SHFILEINFOW>() as UINT,
        SHGFI_PIDL | SHGFI_SYSICONINDEX,
    );
    CoTaskMemFree(pidl);
    let mut icon: HICON = null_mut();
    if ok != 0 {
        if let Some(get_list) = sh_get_image_list() {
            let iid = GUID {
                data1: 0x46EB5926,
                data2: 0x582E,
                data3: 0x4017,
                data4: [0x9F, 0xDF, 0xE8, 0x99, 0x8D, 0xAA, 0x09, 0x50],
            };
            let mut himl: *mut c_void = null_mut();
            let hr2 = get_list(SHIL_JUMBO, &iid, &mut himl);
            if hr2 >= 0 && !himl.is_null() {
                icon = ImageList_GetIcon(himl, sfi.iIcon, ILD_TRANSPARENT);
            }
        }
    }
    let pixels = if !icon.is_null() {
        let p = rasterize_icon(icon, icon_sz);
        DestroyIcon(icon);
        p
    } else {
        Vec::new()
    };
    (name, pixels)
}

unsafe fn measure_line_height(font: HFONT) -> i32 {
    let screen = GetDC(null_mut());
    if screen.is_null() {
        return 28;
    }
    let dc = CreateCompatibleDC(screen);
    ReleaseDC(null_mut(), screen);
    if dc.is_null() {
        return 28;
    }
    let old = SelectObject(dc, font);
    let sample = wide("Ag国");
    let mut r = RECT { left: 0, top: 0, right: 0, bottom: 0 };
    DrawTextW(dc, sample.as_ptr(), -1, &mut r, DT_CALCRECT | DT_SINGLELINE | DT_NOPREFIX);
    SelectObject(dc, old);
    DeleteDC(dc);
    (r.bottom - r.top).max(1)
}

struct DiconScratch {
    dc: HDC,
    bmp: HBITMAP,
    old: HGDIOBJ,
    bits: *mut u8,
    w: i32,
    h: i32,
}

thread_local! {
    static DICON_SCRATCH: std::cell::RefCell<Option<DiconScratch>> =
        std::cell::RefCell::new(None);
}

struct TextScratch {
    screen: HDC,
    dc: HDC,
    bmp: HBITMAP,
    old: HGDIOBJ,
    bits: *mut c_void,
    w: i32,
    h: i32,
}

thread_local! {
    static TEXT_SCRATCH: std::cell::RefCell<Option<TextScratch>> =
        std::cell::RefCell::new(None);
}

unsafe fn draw_text_content(
    content: &mut [u8],
    cw: i32,
    ch: i32,
    text: &str,
    font: HFONT,
    rgb: (u8, u8, u8),
    rect: &RECT,
    flags: UINT,
    clip_top: i32,
    clip_bottom: i32,
    opacity: f32,
) {
    let rw = rect.right - rect.left;
    let rh = rect.bottom - rect.top;
    if rw <= 0 || rh <= 0 || text.is_empty() {
        return;
    }
    TEXT_SCRATCH.with(|cell| {
        let mut opt = cell.borrow_mut();
        if opt.is_none() {
            let screen = GetDC(null_mut());
            if screen.is_null() {
                return;
            }
            let dc = CreateCompatibleDC(screen);
            if dc.is_null() {
                ReleaseDC(null_mut(), screen);
                return;
            }
            *opt = Some(TextScratch {
                screen,
                dc,
                bmp: null_mut(),
                old: null_mut(),
                bits: null_mut(),
                w: 0,
                h: 0,
            });
        }
        let sc = opt.as_mut().unwrap();
        if rw > sc.w || rh > sc.h {
            if !sc.bmp.is_null() {
                if !sc.old.is_null() {
                    SelectObject(sc.dc, sc.old);
                }
                DeleteObject(sc.bmp);
                sc.bmp = null_mut();
                sc.old = null_mut();
                sc.bits = null_mut();
            }
            let nw = rw.max(256);
            let nh = rh.max(64);
            let bi = BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: nw,
                biHeight: -nh,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: 0,
                biSizeImage: 0,
                biXPelsPerMeter: 0,
                biYPelsPerMeter: 0,
                biClrUsed: 0,
                biClrImportant: 0,
            };
            let mut bits: *mut c_void = null_mut();
            let bmp = CreateDIBSection(sc.dc, &bi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
            if bmp.is_null() || bits.is_null() {
                return;
            }
            sc.old = SelectObject(sc.dc, bmp);
            sc.bmp = bmp;
            sc.bits = bits;
            sc.w = nw;
            sc.h = nh;
        }
        let dc = sc.dc;
        let bits = sc.bits as *mut u8;
        let stride = sc.w as usize;
        std::ptr::write_bytes(bits, 0, (sc.w as usize * sc.h as usize * 4));
        let old_font = SelectObject(dc, font);
        SetBkMode(dc, TRANSPARENT);
        SetTextColor(dc, 0x00FF_FFFF);
        let mut lr = RECT {
            left: 0,
            top: 0,
            right: rw,
            bottom: rh,
        };
        let wt = wide(text);
        DrawTextW(dc, wt.as_ptr(), -1, &mut lr, flags);
        for py in 0..rh {
            let y = rect.top + py;
            if y < clip_top || y >= clip_bottom || y < 0 || y >= ch {
                continue;
            }
            for px in 0..rw {
                let x = rect.left + px;
                if x < 0 || x >= cw {
                    continue;
                }
                let idx = (py as usize * stride + px as usize) * 4;
                let b = *bits.add(idx);
                if b == 0 {
                    continue;
                }
                crate::blend_premul(content, cw, x, y, rgb, b as f32 / 255.0 * opacity);
            }
        }
        SelectObject(dc, old_font);
    });
}

fn blend_icon_content(
    content: &mut [u8],
    cw: i32,
    ch: i32,
    icon: &[u8],
    sz: i32,
    dx: i32,
    dy: i32,
    clip_top: i32,
    clip_bottom: i32,
) {
    if icon.len() != (sz * sz * 4) as usize || sz <= 0 {
        return;
    }
    for iy in 0..sz {
        let y = dy + iy;
        if y < clip_top || y >= clip_bottom || y < 0 || y >= ch {
            continue;
        }
        for ix in 0..sz {
            let x = dx + ix;
            if x < 0 || x >= cw {
                continue;
            }
            let i = ((iy * sz + ix) * 4) as usize;
            let a = icon[i + 3];
            if a == 0 {
                continue;
            }
            let b = icon[i];
            let g = icon[i + 1];
            let r = icon[i + 2];
            crate::blend_premul(content, cw, x, y, (r, g, b), a as f32 / 255.0);
        }
    }
}

fn fill_alpha(
    content: &mut [u8],
    cw: i32,
    ch: i32,
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    rgb: (u8, u8, u8),
    alpha: f32,
) {
    let xa = x0.max(0);
    let xb = x1.min(cw);
    let ya = y0.max(0);
    let yb = y1.min(ch);
    for y in ya..yb {
        for x in xa..xb {
            crate::blend_premul(content, cw, x, y, rgb, alpha);
        }
    }
}

fn blend_round_rect(
    content: &mut [u8],
    cw: i32,
    ch: i32,
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
    rad: f32,
    rgb: (u8, u8, u8),
    alpha: f32,
) {
    let xa = x0.floor() as i32;
    let xb = x1.ceil() as i32;
    let ya = y0.floor() as i32;
    let yb = y1.ceil() as i32;
    let cx = (x0 + x1) * 0.5;
    let cy = (y0 + y1) * 0.5;
    let hx = ((x1 - x0) * 0.5 - rad).max(0.0);
    let hy = ((y1 - y0) * 0.5 - rad).max(0.0);
    for y in ya.max(0)..yb.min(ch) {
        for x in xa.max(0)..xb.min(cw) {
            let px = x as f32 + 0.5 - cx;
            let py = y as f32 + 0.5 - cy;
            let dx = px.abs() - hx;
            let dy = py.abs() - hy;
            let ox = dx.max(0.0);
            let oy = dy.max(0.0);
            let d = (ox * ox + oy * oy).sqrt() + dx.max(dy).min(0.0) - rad;
            let cov = (0.5 - d).clamp(0.0, 1.0);
            if cov > 0.0 {
                crate::blend_premul(content, cw, x, y, rgb, alpha * cov);
            }
        }
    }
}

fn blend_round_ring(
    content: &mut [u8],
    cw: i32,
    ch: i32,
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
    rad: f32,
    width: f32,
    rgb: (u8, u8, u8),
    alpha: f32,
) {
    let xa = x0.floor() as i32;
    let xb = x1.ceil() as i32;
    let ya = y0.floor() as i32;
    let yb = y1.ceil() as i32;
    let cx = (x0 + x1) * 0.5;
    let cy = (y0 + y1) * 0.5;
    let hx = ((x1 - x0) * 0.5 - rad).max(0.0);
    let hy = ((y1 - y0) * 0.5 - rad).max(0.0);
    for y in ya.max(0)..yb.min(ch) {
        for x in xa.max(0)..xb.min(cw) {
            let px = x as f32 + 0.5 - cx;
            let py = y as f32 + 0.5 - cy;
            let dx = px.abs() - hx;
            let dy = py.abs() - hy;
            let ox = dx.max(0.0);
            let oy = dy.max(0.0);
            let d = (ox * ox + oy * oy).sqrt() + dx.max(dy).min(0.0) - rad;
            let cov_in = (0.5 - d).clamp(0.0, 1.0);
            let cov_out = (0.5 - (d + width)).clamp(0.0, 1.0);
            let cov = (cov_in - cov_out).clamp(0.0, 1.0);
            if cov > 0.0 {
                crate::blend_premul(content, cw, x, y, rgb, alpha * cov);
            }
        }
    }
}

fn combo_group_for_path(path: &str) -> Option<u8> {
    match classify_desktop_path(path) {
        2 => Some(0),
        7 => Some(1),
        4 => Some(2),
        _ => None,
    }
}

unsafe fn desktop_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    for &csidl in &[CSIDL_DESKTOPDIRECTORY, CSIDL_COMMON_DESKTOPDIRECTORY] {
        let mut buf = [0u16; 260];
        let hr = SHGetFolderPathW(null_mut(), csidl, null_mut(), 0, buf.as_mut_ptr());
        if hr >= 0 {
            let len = buf.iter().position(|&c| c == 0).unwrap_or(0);
            if len > 0 {
                let p = PathBuf::from(String::from_utf16_lossy(&buf[..len]));
                if p.exists() && !dirs.contains(&p) {
                    dirs.push(p);
                }
            }
        }
    }
    dirs
}

fn is_hidden_or_system_path(path: &Path) -> bool {
    let w = wide(&path.to_string_lossy());
    let attrs = unsafe { GetFileAttributesW(w.as_ptr()) };
    attrs != INVALID_FILE_ATTRIBUTES
        && (attrs & (FILE_ATTRIBUTE_HIDDEN | FILE_ATTRIBUTE_SYSTEM)) != 0
}

/// 移动文件/文件夹（同盘重命名，跨盘文件复制后删除；文件夹跨盘 MoveFileEx 不支持，回退 SHFileOperationW）
unsafe fn shell_move_path(src: &str, dst: &str) -> i32 {
    let ws = wide(src);
    let wd = wide(dst);
    if MoveFileExW(ws.as_ptr(), wd.as_ptr(), MOVEFILE_COPY_ALLOWED) != 0 {
        return 0;
    }
    let src_n = src.replace('/', "\\");
    let dst_n = dst.replace('/', "\\");
    let mut from_buf: Vec<u16> = src_n.encode_utf16().collect();
    from_buf.push(0);
    from_buf.push(0);
    let mut to_buf: Vec<u16> = dst_n.encode_utf16().collect();
    to_buf.push(0);
    to_buf.push(0);
    let mut fop: SHFILEOPSTRUCTW = zeroed();
    fop.hwnd = crate::main_hwnd();
    fop.wFunc = FO_MOVE;
    fop.pFrom = from_buf.as_ptr();
    fop.pTo = to_buf.as_mut_ptr();
    fop.fFlags = FOF_NOCONFIRMATION | FOF_SILENT | FOF_NOERRORUI;
    let r = SHFileOperationW(&mut fop);
    if r != 0 {
        r
    } else if fop.fAnyOperationsAborted != 0 {
        1223
    } else {
        0
    }
}

unsafe fn collect_dir_item_paths(dir: &str) -> Vec<String> {
    let mut paths: Vec<String> = Vec::new();
    if let Ok(rd) = std::fs::read_dir(dir) {
        for ent in rd.flatten() {
            let name = ent.file_name().to_string_lossy().to_lowercase();
            if name == "desktop.ini" || name.starts_with('.') || name.starts_with("~$") {
                continue;
            }
            let p = ent.path();
            if is_hidden_or_system_path(&p) {
                continue;
            }
            paths.push(p.to_string_lossy().to_string());
        }
    }
    paths.sort_by_key(|p| p.to_lowercase());
    paths
}

unsafe fn collect_desktop_icon_paths() -> Vec<String> {
    let mut out = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    for dir in desktop_dirs() {
        if let Ok(rd) = std::fs::read_dir(&dir) {
            for ent in rd.flatten() {
                let p = ent.path();
                let name_s = ent.file_name().to_string_lossy().to_lowercase();
                if name_s == "desktop.ini" || name_s.starts_with('.') || name_s.starts_with("~$") {
                    continue;
                }
                if !p.exists() || is_hidden_or_system_path(&p) {
                    continue;
                }
                let path = p.to_string_lossy().to_string();
                if seen.insert(path.to_lowercase()) {
                    out.push(path);
                }
            }
        }
    }
    out
}

unsafe fn collect_desktop_paths() -> Vec<String> {
    let mut out = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    for dir in desktop_dirs() {
        if let Ok(rd) = std::fs::read_dir(&dir) {
            for ent in rd.flatten() {
                let p = ent.path();
                let name = ent.file_name();
                let name_s = name.to_string_lossy().to_lowercase();
                if name_s == "desktop.ini"
                    || name_s.starts_with('.')
                    || name_s.starts_with("~$")
                {
                    continue;
                }
                if is_hidden_or_system_path(&p) {
                    continue;
                }
                let ext = p
                    .extension()
                    .and_then(|e| e.to_str())
                    .map(|e| e.to_lowercase())
                    .unwrap_or_default();
                if matches!(ext.as_str(), "lnk" | "url" | "tmp") {
                    continue;
                }
                let path = p.to_string_lossy().to_string();
                if seen.insert(path.to_lowercase()) {
                    out.push(path);
                }
            }
        }
    }
    out.sort_by_key(|s| s.to_lowercase());
    out
}

unsafe fn pick_files_dialog(owner: HWND) -> Vec<String> {
    let mut buf = vec![0u16; 32768];
    let title = wide("选择要添加到格子的文件");
    let filter: Vec<u16> = "所有文件\0*.*\0\0".encode_utf16().collect();
    let mut ofn: OPENFILENAMEW = zeroed();
    ofn.lStructSize = size_of::<OPENFILENAMEW>() as DWORD;
    ofn.hwndOwner = owner;
    ofn.lpstrFilter = filter.as_ptr();
    ofn.nFilterIndex = 1;
    ofn.lpstrFile = buf.as_mut_ptr();
    ofn.nMaxFile = buf.len() as DWORD;
    ofn.lpstrTitle = title.as_ptr();
    ofn.Flags = OFN_ALLOWMULTISELECT
        | OFN_EXPLORER
        | OFN_FILEMUSTEXIST
        | OFN_PATHMUSTEXIST
        | OFN_HIDEREADONLY
        | OFN_NOCHANGEDIR;
    if GetOpenFileNameW(&mut ofn) == 0 {
        return Vec::new();
    }
    let mut parts: Vec<String> = Vec::new();
    let mut i = 0usize;
    while i < buf.len() && buf[i] != 0 {
        let start = i;
        while i < buf.len() && buf[i] != 0 {
            i += 1;
        }
        parts.push(String::from_utf16_lossy(&buf[start..i]));
        i += 1;
    }
    if parts.is_empty() {
        return Vec::new();
    }
    if parts.len() == 1 {
        return parts;
    }
    let dir = PathBuf::from(&parts[0]);
    parts[1..]
        .iter()
        .map(|n| dir.join(n).to_string_lossy().to_string())
        .collect()
}

unsafe fn pick_folder_dialog(owner: HWND, _initial: Option<&str>) -> Option<String> {
    let mut disp = [0u16; 260];
    let title = wide("选择文件夹");
    let mut bi: BROWSEINFOW = zeroed();
    bi.hwndOwner = owner;
    bi.pszDisplayName = disp.as_mut_ptr();
    bi.lpszTitle = title.as_ptr();
    bi.ulFlags = BIF_RETURNONLYFSDIRS | BIF_NEWDIALOGSTYLE | BIF_EDITBOX;
    let pidl = SHBrowseForFolderW(&bi);
    if pidl.is_null() {
        return None;
    }
    let mut out = [0u16; 260];
    let ok = SHGetPathFromIDListW(pidl, out.as_mut_ptr());
    CoTaskMemFree(pidl);
    if ok == 0 {
        return None;
    }
    let len = out.iter().position(|&c| c == 0).unwrap_or(0);
    if len == 0 {
        return None;
    }
    let s = String::from_utf16_lossy(&out[..len]);
    if Path::new(&s).is_dir() {
        Some(s)
    } else {
        None
    }
}

unsafe fn find_desktop_host() -> HWND {
    // find top-level WorkerW that hosts SHELLDLL_DefView, else Progman
    struct Ctx {
        found: HWND,
    }
    unsafe extern "system" fn enum_proc(h: HWND, l: LPARAM) -> BOOL {
        let ctx = &mut *(l as *mut Ctx);
        let mut cls = [0u16; 128];
        let n = GetClassNameW(h, cls.as_mut_ptr(), cls.len() as i32);
        if n > 0 {
            let c = String::from_utf16_lossy(&cls[..n as usize]);
            if c == "WorkerW" {
                let def = FindWindowExW(h, null_mut(), wide("SHELLDLL_DefView").as_ptr(), null());
                if !def.is_null() {
                    ctx.found = h;
                    return 0;
                }
            }
        }
        1
    }
    let mut ctx = Ctx { found: null_mut() };
    EnumWindows(Some(enum_proc), &mut ctx as *mut Ctx as LPARAM);
    if !ctx.found.is_null() {
        return ctx.found;
    }
    let prog = FindWindowW(wide("Progman").as_ptr(), null_mut());
    if !prog.is_null() {
        return prog;
    }
    FindWindowW(wide("WorkerW").as_ptr(), null_mut())
}

unsafe fn find_desktop_listview() -> HWND {
    let host = find_desktop_host();
    if host.is_null() {
        return null_mut();
    }
    let def = FindWindowExW(host, null_mut(), wide("SHELLDLL_DefView").as_ptr(), null());
    if def.is_null() {
        return null_mut();
    }
    FindWindowExW(def, null_mut(), wide("SysListView32").as_ptr(), null())
}

unsafe fn set_desktop_icons_visible(visible: bool) {
    let lv = find_desktop_listview();
    if !lv.is_null() {
        ShowWindow(lv, if visible { SW_SHOWNOACTIVATE } else { 0 });
    }
}

fn is_shell_desktop_class(name: &str) -> bool {
    matches!(
        name,
        "Progman"
            | "WorkerW"
            | "Shell_TrayWnd"
            | "Shell_SecondaryTrayWnd"
            | "Windows.UI.Core.CoreWindow"
            | "CEF-OSC-WIDGET"
    )
}

/// 强制桌面层窗口（格子/桌面图标）的 z-order 变更只能落到底部。
/// 它们的 owner 是桌面 WorkerW：桌面被激活（如点击桌面空白）时系统会把 owner 和所有
/// owned 窗口一起抬到普通窗口之上，必须在这里拦下。
unsafe fn force_window_pos_bottom(lparam: LPARAM) {
    let wp = lparam as *mut WINDOWPOS;
    if wp.is_null() {
        return;
    }
    if (*wp).flags & SWP_NOZORDER != 0 {
        return;
    }
    if (*wp).hwndInsertAfter != HWND_BOTTOM {
        (*wp).hwndInsertAfter = HWND_BOTTOM;
    }
}

/// 兜底：若桌面层窗口出现在任何普通可见窗口之上，统一压回 HWND_BOTTOM。
unsafe fn lower_raised_desktop_windows(mine: &[HWND]) {
    if mine.is_empty() {
        return;
    }
    let own_pid = GetCurrentProcessId();
    let mut positions: Vec<(HWND, i32)> = Vec::new();
    let mut max_ext: i32 = 0;
    let mut idx: i32 = 0;
    let mut h = GetTopWindow(null_mut());
    while !h.is_null() {
        idx += 1;
        if mine.contains(&h) {
            positions.push((h, idx));
        } else if IsWindowVisible(h) != 0 && IsIconic(h) == 0 {
            let ex = GetWindowLongPtrW(h, GWL_EXSTYLE) as u32;
            if (ex & WS_EX_TOPMOST) == 0 {
                let mut cloaked: u32 = 0;
                let hr = DwmGetWindowAttribute(
                    h,
                    DWMWA_CLOAKED,
                    &mut cloaked as *mut u32 as *mut c_void,
                    size_of::<u32>() as DWORD,
                );
                if !(hr >= 0 && cloaked != 0) {
                    let mut pid: DWORD = 0;
                    GetWindowThreadProcessId(h, &mut pid);
                    if pid != own_pid {
                        let mut cls = [0u16; 128];
                        let n = GetClassNameW(h, cls.as_mut_ptr(), 128);
                        let name = if n > 0 {
                            String::from_utf16_lossy(&cls[..n as usize])
                        } else {
                            String::new()
                        };
                        if !is_shell_desktop_class(&name) {
                            max_ext = idx;
                        }
                    }
                }
            }
        }
        h = GetWindow(h, GW_HWNDNEXT);
    }
    for (hwnd, pos) in positions {
        if pos < max_ext && IsWindow(hwnd) != 0 {
            SetWindowPos(
                hwnd,
                HWND_BOTTOM,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            );
        }
    }
}

unsafe fn box_occluded(hwnd: HWND, x: i32, y: i32, w: i32, h: i32) -> bool {
    struct Ctx {
        target: HWND,
        pid: DWORD,
        x1: i32,
        y1: i32,
        x2: i32,
        y2: i32,
        found: bool,
    }
    unsafe extern "system" fn cb(h: HWND, l: LPARAM) -> BOOL {
        let c = &mut *(l as *mut Ctx);
        if h == c.target {
            return 0;
        }
        if IsWindowVisible(h) == 0 || IsIconic(h) != 0 {
            return 1;
        }
        let ex = GetWindowLongPtrW(h, GWL_EXSTYLE) as u32;
        if (ex & (WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW)) != 0 {
            return 1;
        }
        let mut cloaked: u32 = 0;
        let hr = DwmGetWindowAttribute(
            h,
            DWMWA_CLOAKED,
            &mut cloaked as *mut u32 as *mut c_void,
            size_of::<u32>() as DWORD,
        );
        if hr >= 0 && cloaked != 0 {
            return 1;
        }
        let mut pid: DWORD = 0;
        GetWindowThreadProcessId(h, &mut pid);
        if pid == c.pid {
            return 1;
        }
        let mut cls = [0u16; 128];
        let n = GetClassNameW(h, cls.as_mut_ptr(), 128);
        if n > 0 {
            let name = String::from_utf16_lossy(&cls[..n as usize]);
            if matches!(
                name.as_str(),
                "Progman"
                    | "WorkerW"
                    | "Shell_TrayWnd"
                    | "Shell_SecondaryTrayWnd"
                    | "Windows.UI.Core.CoreWindow"
                    | "CEF-OSC-WIDGET"
            ) {
                return 1;
            }
        }
        let mut r = RECT::default();
        GetWindowRect(h, &mut r);
        let ix1 = r.left.max(c.x1);
        let iy1 = r.top.max(c.y1);
        let ix2 = r.right.min(c.x2);
        let iy2 = r.bottom.min(c.y2);
        if ix2 > ix1 && iy2 > iy1 {
            let area = (ix2 - ix1) as i64 * (iy2 - iy1) as i64;
            let box_area = (c.x2 - c.x1) as i64 * (c.y2 - c.y1) as i64;
            if area * 100 >= box_area * 12 {
                c.found = true;
                return 0;
            }
        }
        1
    }
    let mut pid: DWORD = 0;
    GetWindowThreadProcessId(hwnd, &mut pid);
    let mut ctx = Ctx {
        target: hwnd,
        pid,
        x1: x,
        y1: y,
        x2: x + w,
        y2: y + h,
        found: false,
    };
    EnumWindows(Some(cb), &mut ctx as *mut Ctx as LPARAM);
    ctx.found
}

fn normalize_menu_text(raw: &str) -> String {
    let s: String = raw
        .chars()
        .filter(|c| !matches!(*c, '&' | '\u{200b}' | '\u{200c}' | '\u{200d}'))
        .collect();
    let t = s.trim();
    let mut end = t.len();
    if t.ends_with(')') {
        let b = t.as_bytes();
        if b.len() >= 3 && b[b.len() - 3] == b'(' && b[b.len() - 2].is_ascii_alphabetic() {
            end = t.len() - 3;
        }
    }
    t[..end].trim().to_string()
}

fn is_native_item_verb(raw: &str) -> bool {
    let n = normalize_menu_text(raw);
    let t = n.as_str();
    if t == "打开" || t == "打开方式" || t.starts_with("打开方式") || t == "打开文件所在的位置" || t == "打开文件位置" {
        return true;
    }
    if t.starts_with("以管理员身份运行") || t.contains("兼容性疑难解答") {
        return true;
    }
    if t.contains("固定到") || (t.contains("取消") && (t.contains("固定") || t.contains("开始"))) {
        return true;
    }
    if t.contains("回收站") && (t.contains("清空") || t == "打开") {
        return true;
    }
    if t.contains("Microsoft Defender") {
        return true;
    }
    if t.contains("还原以前的版本")
        || t.contains("复制文件地址")
        || t.contains("复制为路径")
        || t.contains("授予访问权限")
        || t.contains("包含到库中")
    {
        return true;
    }
    matches!(
        t,
        "发送到"
            | "剪切"
            | "复制"
            | "粘贴"
            | "删除"
            | "重命名"
            | "创建快捷方式"
            | "属性"
            | "共享"
            | "脱机可用"
            | "还原"
            | "撤销"
            | "重做"
            | "刻录到光盘"
    )
}

unsafe fn filter_native_item_menu(menu: HMENU) {
    let n = GetMenuItemCount(menu);
    for i in (0..n).rev() {
        let mut buf = [0u16; 160];
        let len = GetMenuStringW(menu, i as u32, buf.as_mut_ptr(), 159, 0x400);
        if len <= 0 {
            continue;
        }
        let txt = String::from_utf16_lossy(&buf[..len as usize]);
        if !is_native_item_verb(&txt) {
            DeleteMenu(menu, i as u32, 0x400);
        }
    }
    for _ in 0..16 {
        let n = GetMenuItemCount(menu);
        let mut removed = false;
        for i in (0..n).rev() {
            let mut b = [0u16; 4];
            let len = GetMenuStringW(menu, i as u32, b.as_mut_ptr(), 3, 0x400);
            if len > 0 {
                continue;
            }
            let mut prev_sep = i == 0;
            if !prev_sep {
                let mut pbuf = [0u16; 4];
                prev_sep = GetMenuStringW(menu, (i - 1) as u32, pbuf.as_mut_ptr(), 3, 0x400) <= 0;
            }
            let mut next_sep = i == n - 1;
            if !next_sep {
                let mut nbuf = [0u16; 4];
                next_sep = GetMenuStringW(menu, (i + 1) as u32, nbuf.as_mut_ptr(), 3, 0x400) <= 0;
            }
            if prev_sep || next_sep {
                DeleteMenu(menu, i as u32, 0x400);
                removed = true;
            }
        }
        if !removed {
            break;
        }
    }
}

unsafe fn context_menu_for_item(
    path: &str,
    recycle: bool,
    owner: HWND,
) -> (*mut c_void, *mut c_void, *mut c_void) {
    let mut pidl: *mut c_void = null_mut();
    if recycle {
        if SHGetSpecialFolderLocation(null_mut(), CSIDL_BITBUCKET, &mut pidl) < 0 || pidl.is_null() {
            return (null_mut(), null_mut(), null_mut());
        }
    } else {
        let wp = wide(path);
        let mut sfgao: u32 = 0;
        if SHParseDisplayName(wp.as_ptr(), null_mut(), &mut pidl, 0, &mut sfgao) < 0 || pidl.is_null() {
            return (null_mut(), null_mut(), null_mut());
        }
    }
    let iid_folder = GUID {
        data1: 0x000214E6,
        data2: 0,
        data3: 0,
        data4: [0xC0, 0, 0, 0, 0, 0, 0, 0x46],
    };
    let mut parent: *mut c_void = null_mut();
    let mut child: *const c_void = null_mut();
    let hr = SHBindToParent(pidl, &iid_folder, &mut parent, &mut child);
    let mut cm: *mut c_void = null_mut();
    if hr >= 0 && !parent.is_null() && !child.is_null() {
        let vtbl = *(parent as *mut *const usize);
        let getui: extern "system" fn(
            *mut c_void,
            HWND,
            u32,
            *const *const c_void,
            *const GUID,
            *mut u32,
            *mut *mut c_void,
        ) -> i32 = std::mem::transmute(*vtbl.add(10));
        let iid_ctx = GUID {
            data1: 0x000214E4,
            data2: 0,
            data3: 0,
            data4: [0xC0, 0, 0, 0, 0, 0, 0, 0x46],
        };
        let arr = [child];
        let _ = getui(parent, owner, 1, arr.as_ptr(), &iid_ctx, null_mut(), &mut cm);
    } else {
    }
    (cm, parent, pidl)
}

unsafe fn show_native_shell_menu(
    owner_hwnd: HWND,
    path: &str,
    recycle: bool,
    extras: &[(usize, &str)],
    hide_delete: bool,
) -> usize {
    let mut init_hr = CoInitializeEx(null_mut(), 0x2);
    if init_hr < 0 {
        init_hr = -1;
    }
    let dlg_owner = {
        let mh = crate::main_hwnd();
        if mh.is_null() { owner_hwnd } else { mh }
    };
    let (cm, parent, pidl) = context_menu_for_item(path, recycle, dlg_owner);
    if cm.is_null() {
        if !parent.is_null() {
            let pvtbl = *(parent as *mut *const usize);
            let rel: extern "system" fn(*mut c_void) -> u32 = std::mem::transmute(*pvtbl.add(2));
            rel(parent);
        }
        if !pidl.is_null() {
            CoTaskMemFree(pidl);
        }
        if init_hr == 0 {
            CoUninitialize();
        }
        return 0;
    }
    let cmvtbl = *(cm as *mut *const usize);
    let menu = CreatePopupMenu();
    let query: extern "system" fn(*mut c_void, HMENU, u32, u32, u32, u32) -> i32 =
        std::mem::transmute(*cmvtbl.add(3));
    let hr = query(cm, menu, 0, 1, 0x6FFF, CMF_EXPLORE);
    if hr < 0 || menu.is_null() {
        if !menu.is_null() {
            DestroyMenu(menu);
        }
        let rel: extern "system" fn(*mut c_void) -> u32 = std::mem::transmute(*cmvtbl.add(2));
        rel(cm);
        if !parent.is_null() {
            let pvtbl = *(parent as *mut *const usize);
            let relp: extern "system" fn(*mut c_void) -> u32 = std::mem::transmute(*pvtbl.add(2));
            relp(parent);
        }
        if !pidl.is_null() {
            CoTaskMemFree(pidl);
        }
        if init_hr == 0 {
            CoUninitialize();
        }
        return 0;
    }
    filter_native_item_menu(menu);
    let hide_native_delete = hide_delete;
    if extras.iter().any(|(_, label)| *label == "重命名") || hide_native_delete {
        let n = GetMenuItemCount(menu);
        for i in (0..n).rev() {
            let mut buf = [0u16; 160];
            let len = GetMenuStringW(menu, i as u32, buf.as_mut_ptr(), 159, 0x400);
            if len > 0 {
                let txt = String::from_utf16_lossy(&buf[..len as usize]);
                let norm = normalize_menu_text(&txt);
                let drop_rename = extras.iter().any(|(_, label)| *label == "重命名") && norm == "重命名";
                let drop_delete = hide_native_delete && norm == "删除";
                if drop_rename || drop_delete {
                    DeleteMenu(menu, i as u32, 0x400);
                }
            }
        }
    }
    if !extras.is_empty() {
        if GetMenuItemCount(menu) > 0 {
            AppendMenuW(menu, MF_SEPARATOR, 0, null());
        }
        for (id, label) in extras {
            let w = wide(label);
            AppendMenuW(menu, MF_STRING, *id, w.as_ptr());
        }
    }
    let qi: extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> i32 =
        std::mem::transmute(*cmvtbl);
    let iid_ctx2 = GUID {
        data1: 0x000214F4,
        data2: 0,
        data3: 0,
        data4: [0xC0, 0, 0, 0, 0, 0, 0, 0x46],
    };
    let mut ctx2: *mut c_void = null_mut();
    let _ = qi(cm, &iid_ctx2, &mut ctx2);
    let mut cur = POINT::default();
    GetCursorPos(&mut cur);
    let owner = dlg_owner;
    MENU_CTX2.store(ctx2, Ordering::Relaxed);
    let old = SetWindowLongPtrW(owner, GWLP_WNDPROC, shell_menu_hook_wndproc as isize);
    MENU_OWNER_OLD.store(old, Ordering::Relaxed);
    SetForegroundWindow(owner);
    crate::set_modal_open(true);
    let cmd = TrackPopupMenu(
        menu,
        TPM_RIGHTBUTTON | TPM_RETURNCMD,
        cur.x,
        cur.y,
        0,
        owner,
        null(),
    ) as usize;
    crate::set_modal_open(false);
    let old2 = MENU_OWNER_OLD.swap(0, Ordering::Relaxed);
    if old2 != 0 {
        SetWindowLongPtrW(owner, GWLP_WNDPROC, old2);
    }
    MENU_CTX2.store(null_mut(), Ordering::Relaxed);
    PostMessageW(owner, WM_NULL, 0, 0);
    DestroyMenu(menu);
    let mut custom = 0usize;
    if cmd >= 0x9000 {
        custom = cmd;
    } else if cmd > 0 {
        let rel = (cmd - 1) as usize;
        let mut info: CMInvokeCommandInfoEx = zeroed();
        info.cbSize = size_of::<CMInvokeCommandInfoEx>() as u32;
        info.fMask = CMIC_MASK_UNICODE | CMIC_MASK_PTINVOKE;
        info.hwnd = owner;
        info.lpVerb = rel as *const i8;
        info.lpVerbW = rel as *const u16;
        info.nShow = SW_SHOWNORMAL;
        info.ptInvoke = cur;
        let invoke: extern "system" fn(*mut c_void, *const CMInvokeCommandInfoEx) -> i32 =
            std::mem::transmute(*cmvtbl.add(4));
        invoke(cm, &info);
    }
    if !ctx2.is_null() {
        let cvtbl = *(ctx2 as *mut *const usize);
        let rel: extern "system" fn(*mut c_void) -> u32 = std::mem::transmute(*cvtbl.add(2));
        rel(ctx2);
    }
    let rel: extern "system" fn(*mut c_void) -> u32 = std::mem::transmute(*cmvtbl.add(2));
    rel(cm);
    if !parent.is_null() {
        let pvtbl = *(parent as *mut *const usize);
        let relp: extern "system" fn(*mut c_void) -> u32 = std::mem::transmute(*pvtbl.add(2));
        relp(parent);
    }
    if !pidl.is_null() {
        CoTaskMemFree(pidl);
    }
    if init_hr == 0 {
        CoUninitialize();
    }
    custom
}

unsafe fn open_path(hwnd: HWND, path: &str) {
    let op = wide("open");
    let target = if is_recycle_path(path) {
        "shell:RecycleBinFolder".to_string()
    } else {
        path.to_string()
    };
    let wpath = wide(&target);
    ShellExecuteW(hwnd, op.as_ptr(), wpath.as_ptr(), null(), null(), SW_SHOWNORMAL);
}

fn locate_path(path: &str) {
    let _ = std::process::Command::new("explorer.exe")
        .arg(format!("/select,\"{}\"", path))
        .creation_flags(CREATE_NO_WINDOW)
        .spawn();
}

const PIN_EXTRA_ID: usize = 0x9005;
const DICON_DEL_SELECTED: usize = 0x9006;
const PIN_HELPER_SCRIPT: &[u8] = include_bytes!("../../assets/Pin-Taskbar.ps1");
const PIN_HELPER_LICENSE: &[u8] = include_bytes!("../../assets/Pin-Taskbar.LICENCE");

fn is_pinnable_path(path: &str) -> bool {
    let low = path.to_lowercase();
    low.ends_with(".lnk") || low.ends_with(".exe")
}

/// 后台调用内置 Pin-Taskbar 脚本固定到任务栏（直接写 Taskband 数据并通知任务栏）
fn pin_to_taskbar_async(path: String) {
    std::thread::spawn(move || {
        let Ok(local) = std::env::var("LOCALAPPDATA") else {
            return;
        };
        let dir = std::path::PathBuf::from(local).join("FloatingTools");
        if std::fs::create_dir_all(&dir).is_err() {
            return;
        }
        let license = dir.join("Pin-Taskbar.LICENCE");
        let need_license = match std::fs::read(&license) {
            Ok(b) => b != PIN_HELPER_LICENSE,
            Err(_) => true,
        };
        if need_license && std::fs::write(&license, PIN_HELPER_LICENSE).is_err() {
            return;
        }
        let script = dir.join("Pin-Taskbar.ps1");
        let need_write = match std::fs::read(&script) {
            Ok(b) => b != PIN_HELPER_SCRIPT,
            Err(_) => true,
        };
        if need_write && std::fs::write(&script, PIN_HELPER_SCRIPT).is_err() {
            return;
        }
        let out = std::process::Command::new("powershell")
            .args([
                "-NoProfile",
                "-ExecutionPolicy",
                "Bypass",
                "-WindowStyle",
                "Hidden",
                "-File",
            ])
            .arg(&script)
            .arg(&path)
            .creation_flags(CREATE_NO_WINDOW)
            .output();
        match out {
            Ok(o) if o.status.success() => crate::log(&format!("固定到任务栏(成功): {}", path)),
            Ok(o) => crate::log(&format!(
                "固定到任务栏(失败 code={:?}): {}",
                o.status.code(),
                path
            )),
            Err(e) => crate::log(&format!("固定到任务栏启动失败: {} ({})", e, path)),
        }
    });
}

unsafe fn menu_add(menu: HMENU, items: &mut Vec<Vec<u16>>, flags: UINT, id: usize, text: &str) {
    let w = wide(text);
    AppendMenuW(menu, flags, id, w.as_ptr());
    items.push(w);
}

unsafe fn menu_add_sub(menu: HMENU, items: &mut Vec<Vec<u16>>, sub: HMENU, text: &str) {
    let w = wide(text);
    AppendMenuW(menu, MF_POPUP, sub as usize, w.as_ptr());
    items.push(w);
}

unsafe fn mgr_panel_opacity() -> f32 {
    let p = MANAGER.load(Ordering::Relaxed);
    if p.is_null() { 0.58 } else { (*p).panel_opacity }
}
unsafe fn mgr_panel_refract() -> f32 {
    let p = MANAGER.load(Ordering::Relaxed);
    if p.is_null() { 1.0 } else { (*p).panel_refract }
}
unsafe fn mgr_radius_dip() -> f64 {
    let p = MANAGER.load(Ordering::Relaxed);
    if p.is_null() { 8.0 } else { (*p).box_radius_dip }
}
unsafe fn mgr_text_shadow() -> bool {
    let p = MANAGER.load(Ordering::Relaxed);
    if p.is_null() { true } else { (*p).text_shadow }
}

unsafe fn show_box_menu(hwnd: HWND, box_idx: Option<usize>, item_idx: Option<usize>) {
    if let (Some(bi), Some(ii)) = (box_idx, item_idx) {
        // 右键项目若属于多选（框选/Ctrl/Shift）集合，则移除/删除按整组选中项批量执行
        let (path, pinned, multi_count) = {
            let p = MANAGER.load(Ordering::Relaxed);
            if p.is_null() {
                (String::new(), false, 0usize)
            } else {
                let m = &*p;
                match m.boxes.get(bi).and_then(|b| b.items.get(ii)) {
                    Some(it) => {
                        let low = it.path.to_lowercase();
                        let b = &m.boxes[bi];
                        let mc = if b.kind != 6 && b.multi_sel.len() > 1 && b.multi_sel.contains(&low) {
                            b.multi_sel.len()
                        } else {
                            0
                        };
                        (it.path.clone(), it.pinned, mc)
                    }
                    None => (String::new(), false, 0),
                }
            }
        };
        if path.is_empty() {
            return;
        }
        let pin_label = if pinned { "取消置顶" } else { "置顶" };
        let rm_label = if multi_count > 1 {
            format!("从格子移除（{} 项）", multi_count)
        } else {
            "从格子移除".to_string()
        };
        let del_label = if multi_count > 1 {
            format!("删除到回收站（{} 项）", multi_count)
        } else {
            "删除到回收站".to_string()
        };
        let mut extras_owned: Vec<(usize, String)> = vec![
            (0x9004, "重命名".to_string()),
            (0x9001, pin_label.to_string()),
            (0x9002, rm_label),
            (0x9003, del_label),
        ];
        if is_pinnable_path(&path) {
            extras_owned.push((PIN_EXTRA_ID, "固定到任务栏".to_string()));
        }
        let extras_ref: Vec<(usize, &str)> =
            extras_owned.iter().map(|(id, s)| (*id, s.as_str())).collect();
        let sel = show_native_shell_menu(hwnd, &path, false, &extras_ref, multi_count > 1);
        let ptr = MANAGER.load(Ordering::Relaxed);
        if !ptr.is_null() {
            let mgr = &mut *ptr;
            match sel {
                0x9004 => {
                    // 菜单关闭后系统会把前台还原给桌面宿主窗口，延迟到激活还原完成后再进入重命名
                    if let Some(bh) = mgr.boxes.get(bi).map(|b| b.hwnd) {
                        if !bh.is_null() {
                            SetTimer(bh, RENAME_TIMER_ITEM_BASE + ii, 80, null());
                        }
                    }
                }
                0x9001 => mgr.toggle_pin(bi, ii),
                0x9002 => {
                    if multi_count > 1 {
                        mgr.remove_selected_items(bi);
                    } else {
                        mgr.remove_item(bi, ii);
                    }
                }
                0x9003 => {
                    if multi_count > 1 {
                        mgr.delete_selected_recycle(bi);
                    } else {
                        mgr.delete_item_recycle(bi, ii);
                    }
                }
                PIN_EXTRA_ID => pin_to_taskbar_async(path.clone()),
                _ => {}
            }
        }
        let box_hwnd = if ptr.is_null() {
            null_mut()
        } else {
            (&*ptr).boxes.get(bi).map(|b| b.hwnd).unwrap_or(null_mut())
        };
        if !box_hwnd.is_null() && IsWindow(box_hwnd) != 0 {
            PostMessageW(box_hwnd, WM_NULL, 0, 0);
            SetWindowPos(
                box_hwnd,
                HWND_BOTTOM,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            );
        }
        return;
    }
    let cur = {
        let mut p = POINT::default();
        GetCursorPos(&mut p);
        p
    };
    let menu = CreatePopupMenu();
    if menu.is_null() {
        return;
    }
    let mut items: Vec<Vec<u16>> = Vec::new();
    if let Some(bi) = box_idx {
        let (locked, sort_mode, sort_desc, icon_size, kind, map_sub, sel_count) = {
            let p = MANAGER.load(Ordering::Relaxed);
            if p.is_null() {
                (false, 0u8, false, 1u8, 0u8, String::new(), 0usize)
            } else {
                let m = &*p;
                let b = &m.boxes[bi];
                (
                    b.locked,
                    b.sort_mode,
                    b.sort_desc,
                    b.icon_size,
                    b.kind,
                    b.map_sub.clone(),
                    b.multi_sel.len(),
                )
            }
        };
        if sel_count > 1 && kind != 6 {
            let del_label = format!("删除选中项到回收站（{} 项）", sel_count);
            menu_add(menu, &mut items, MF_STRING, CM_DEL_SELECTED, &del_label);
            let rm_label = format!("从格子移除选中（{} 项）", sel_count);
            menu_add(menu, &mut items, MF_STRING, CM_REMOVE_SELECTED, &rm_label);
            menu_add(menu, &mut items, MF_SEPARATOR, 0, "");
        }
        menu_add(menu, &mut items, MF_STRING, CM_NEW_FOLDER, "新建文件夹");
        menu_add(menu, &mut items, MF_STRING, CM_ADD_FILE, "添加文件…");
        menu_add(menu, &mut items, MF_STRING, CM_ADD_FOLDER, "添加文件夹…");
        menu_add(menu, &mut items, MF_STRING, CM_RENAME, "重命名");
        menu_add(menu, &mut items, MF_STRING, CM_REFRESH, "刷新图标");
        menu_add(menu, &mut items, MF_SEPARATOR, 0, "");
        let kind_menu = CreatePopupMenu();
        if !kind_menu.is_null() {
            let kinds: [(usize, &str, u8); 3] = [
                (CM_KIND_MANUAL, "手动整理", 0),
                (CM_KIND_DIR, "自动收集：文件夹", 1),
                (CM_KIND_COMBO, "自动收集：文档/程序脚本/其他（同格切换）", 5),
            ];
            for (id, label, k) in kinds {
                menu_add(
                    kind_menu,
                    &mut items,
                    MF_STRING | if kind == k { MF_CHECKED } else { 0 },
                    id,
                    label,
                );
            }
            menu_add_sub(menu, &mut items, kind_menu, "自动分类");
        }
        menu_add(
            menu,
            &mut items,
            MF_STRING,
            CM_MAP_CHOOSE,
            if kind == 6 {
                "重新选择映射文件夹…"
            } else {
                "映射文件夹…"
            },
        );
        if kind == 6 && !map_sub.is_empty() {
            menu_add(menu, &mut items, MF_STRING, CM_MAP_UP, "返回上级目录");
        }
        menu_add(menu, &mut items, MF_SEPARATOR, 0, "");
        menu_add(
            menu,
            &mut items,
            MF_STRING | if locked { MF_CHECKED } else { 0 },
            CM_LOCK,
            "锁定位置和大小",
        );
        let sort_menu = CreatePopupMenu();
        if !sort_menu.is_null() {
            let modes: [(usize, &str, u8); 6] = [
                (CM_SORT_MANUAL, "手动", 0),
                (CM_SORT_NAME, "名称", 1),
                (CM_SORT_TYPE, "类型", 2),
                (CM_SORT_TIME, "修改时间", 3),
                (CM_SORT_COUNT, "打开次数", 4),
                (CM_SORT_RECENT, "最近点击", 5),
            ];
            for (id, label, mode) in modes {
                menu_add(
                    sort_menu,
                    &mut items,
                    MF_STRING | if sort_mode == mode { MF_CHECKED } else { 0 },
                    id,
                    label,
                );
            }
            menu_add(sort_menu, &mut items, MF_SEPARATOR, 0, "");
            menu_add(
                sort_menu,
                &mut items,
                MF_STRING | if sort_desc { MF_CHECKED } else { 0 },
                CM_SORT_DIR,
                "倒序",
            );
            menu_add_sub(menu, &mut items, sort_menu, "排序");
        }
        let size_menu = CreatePopupMenu();
        if !size_menu.is_null() {
            let sizes: [(usize, &str, u8); 3] = [
                (CM_SIZE_S, "小图标", 0),
                (CM_SIZE_M, "中图标", 1),
                (CM_SIZE_L, "大图标", 2),
            ];
            for (id, label, sz) in sizes {
                menu_add(
                    size_menu,
                    &mut items,
                    MF_STRING | if icon_size == sz { MF_CHECKED } else { 0 },
                    id,
                    label,
                );
            }
            menu_add_sub(menu, &mut items, size_menu, "图标大小");
        }
        let appear_menu = CreatePopupMenu();
        if !appear_menu.is_null() {
            let cur_op = (mgr_panel_opacity() * 100.0).round() as u32;
            let cur_rf = (mgr_panel_refract() * 100.0).round() as u32;
            let cur_rad = mgr_radius_dip();
            let cur_sh = mgr_text_shadow();
            menu_add(appear_menu, &mut items, MF_STRING | if cur_op <= 45 { MF_CHECKED } else { 0 }, CM_APPEAR_OP_LO, "透明度：更透");
            menu_add(appear_menu, &mut items, MF_STRING | if cur_op > 45 && cur_op < 70 { MF_CHECKED } else { 0 }, CM_APPEAR_OP_STD, "透明度：标准");
            menu_add(appear_menu, &mut items, MF_STRING | if cur_op >= 70 { MF_CHECKED } else { 0 }, CM_APPEAR_OP_HI, "透明度：更实");
            menu_add(appear_menu, &mut items, MF_SEPARATOR, 0, "");
            menu_add(appear_menu, &mut items, MF_STRING | if cur_rf <= 70 { MF_CHECKED } else { 0 }, CM_APPEAR_RF_LO, "毛玻璃：弱");
            menu_add(appear_menu, &mut items, MF_STRING | if cur_rf > 70 && cur_rf < 130 { MF_CHECKED } else { 0 }, CM_APPEAR_RF_STD, "毛玻璃：标准");
            menu_add(appear_menu, &mut items, MF_STRING | if cur_rf >= 130 { MF_CHECKED } else { 0 }, CM_APPEAR_RF_HI, "毛玻璃：强");
            menu_add(appear_menu, &mut items, MF_SEPARATOR, 0, "");
            menu_add(appear_menu, &mut items, MF_STRING | if cur_rad <= 6.0 { MF_CHECKED } else { 0 }, CM_APPEAR_RAD_S, "圆角：小");
            menu_add(appear_menu, &mut items, MF_STRING | if cur_rad > 6.0 && cur_rad < 11.0 { MF_CHECKED } else { 0 }, CM_APPEAR_RAD_M, "圆角：标准");
            menu_add(appear_menu, &mut items, MF_STRING | if cur_rad >= 11.0 { MF_CHECKED } else { 0 }, CM_APPEAR_RAD_L, "圆角：大");
            menu_add(appear_menu, &mut items, MF_SEPARATOR, 0, "");
            menu_add(appear_menu, &mut items, MF_STRING | if cur_sh { MF_CHECKED } else { 0 }, CM_APPEAR_SHADOW, "文字阴影");
            menu_add_sub(menu, &mut items, appear_menu, "外观");
        }
        menu_add(menu, &mut items, MF_SEPARATOR, 0, "");
        menu_add(menu, &mut items, MF_STRING, CM_DELETE_BOX, "删除格子");
    }
    // 菜单 owner 用主窗口（非桌面层/无跨进程 owner）；用桌面层格子窗口当 owner 时 Win11 菜单文字不渲染
    let menu_owner = {
        let m = crate::main_hwnd();
        if m.is_null() { hwnd } else { m }
    };
    SetForegroundWindow(menu_owner);
    crate::set_modal_open(true);
    let cmd = TrackPopupMenu(
        menu,
        TPM_RIGHTBUTTON | TPM_RETURNCMD,
        cur.x,
        cur.y,
        0,
        menu_owner,
        null(),
    );
    crate::set_modal_open(false);
    DestroyMenu(menu);
    PostMessageW(hwnd, WM_NULL, 0, 0);
    SetWindowPos(
        hwnd,
        HWND_BOTTOM,
        0,
        0,
        0,
        0,
        SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
    );
    let cmd = cmd as usize;
    if cmd == 0 {
        return;
    }
    let mgr = &mut *MANAGER.load(Ordering::Relaxed);
    if let Some(bi) = box_idx {
        match cmd {
            CM_NEW_FOLDER => mgr.create_folder_in_box(bi),
            CM_ADD_FILE => mgr.add_pick_files(bi),
            CM_ADD_FOLDER => mgr.add_pick_folder(bi),
            CM_KIND_MANUAL => mgr.set_box_kind(bi, 0),
            CM_KIND_DIR => mgr.set_box_kind(bi, 1),
            CM_KIND_DOC => mgr.set_box_kind(bi, 2),
            CM_KIND_IMG => mgr.set_box_kind(bi, 3),
            CM_KIND_OTHER => mgr.set_box_kind(bi, 4),
            CM_KIND_COMBO => mgr.set_box_kind(bi, 5),
            CM_MAP_CHOOSE => mgr.choose_map_folder(bi),
            CM_MAP_UP => mgr.map_go_up(bi),
            CM_RENAME => {
                // 同右键菜单重命名：等系统还原前台激活后再进入编辑，避免 EDIT 刚获焦就被 WM_KILLFOCUS 关闭
                if let Some(bh) = mgr.boxes.get(bi).map(|b| b.hwnd) {
                    if !bh.is_null() {
                        SetTimer(bh, RENAME_TIMER_BOX, 80, null());
                    }
                }
            }
            CM_REFRESH => mgr.refresh_box(bi),
            CM_DEL_SELECTED => mgr.delete_selected_recycle(bi),
            CM_REMOVE_SELECTED => mgr.remove_selected_items(bi),
            CM_DELETE_BOX => mgr.delete_box(bi),
            CM_LOCK => mgr.set_locked(bi, !mgr.boxes[bi].locked),
            CM_SORT_MANUAL => mgr.set_sort_mode(bi, 0),
            CM_SORT_NAME => mgr.set_sort_mode(bi, 1),
            CM_SORT_TYPE => mgr.set_sort_mode(bi, 2),
            CM_SORT_TIME => mgr.set_sort_mode(bi, 3),
            CM_SORT_COUNT => mgr.set_sort_mode(bi, 4),
            CM_SORT_RECENT => mgr.set_sort_mode(bi, 5),
            CM_SORT_DIR => mgr.set_sort_desc(bi, !mgr.boxes[bi].sort_desc),
            CM_APPEAR_OP_LO => mgr.set_appearance("DESKORG_OPACITY", "42"),
            CM_APPEAR_OP_STD => mgr.set_appearance("DESKORG_OPACITY", "58"),
            CM_APPEAR_OP_HI => mgr.set_appearance("DESKORG_OPACITY", "78"),
            CM_APPEAR_RF_LO => mgr.set_appearance("DESKORG_REFRACT", "60"),
            CM_APPEAR_RF_STD => mgr.set_appearance("DESKORG_REFRACT", "100"),
            CM_APPEAR_RF_HI => mgr.set_appearance("DESKORG_REFRACT", "145"),
            CM_APPEAR_RAD_S => mgr.set_appearance("DESKORG_RADIUS", "4"),
            CM_APPEAR_RAD_M => mgr.set_appearance("DESKORG_RADIUS", "8"),
            CM_APPEAR_RAD_L => mgr.set_appearance("DESKORG_RADIUS", "14"),
            CM_APPEAR_SHADOW => {
                let nv = !mgr.text_shadow;
                mgr.set_appearance("DESKORG_TEXT_SHADOW", if nv { "1" } else { "0" });
            }
            CM_SIZE_S => mgr.set_icon_size(bi, 0),
            CM_SIZE_M => mgr.set_icon_size(bi, 1),
            CM_SIZE_L => mgr.set_icon_size(bi, 2),
            _ => {}
        }
    }
}

impl Manager {
    unsafe fn persist(&self) {
        let mut text = String::new();
        for b in &self.boxes {
            let items: &[BoxItem] = b
                .browse
                .as_ref()
                .map(|br| br.saved_items.as_slice())
                .unwrap_or(&b.items);
            text.push_str(&format!(
                "BOX|{}|{}|{}|{}|{}",
                encode_b64(&b.title),
                b.x,
                b.y,
                b.w,
                b.h
            ));
            for it in items {
                text.push('|');
                text.push_str(&encode_b64(&it.path));
            }
            text.push_str(&format!(
                "|OPT|sort={}|desc={}|locked={}|size={}|kind={}|grp={}|arr={}|tord={}{}{}",
                b.sort_mode,
                if b.sort_desc { 1 } else { 0 },
                if b.locked { 1 } else { 0 },
                b.icon_size,
                b.kind,
                b.group,
                if b.arranged { 1 } else { 0 },
                b.tab_order[0],
                b.tab_order[1],
                b.tab_order[2]
            ));
            if !b.map_root.is_empty() {
                text.push_str("|map=");
                text.push_str(&encode_b64(&b.map_root));
            }
            for p in &b.pin_paths {
                text.push_str("|pin=");
                text.push_str(&encode_b64(p));
            }
            for p in &b.extra_items {
                text.push_str("|extra=");
                text.push_str(&encode_b64(p));
            }
            for it in items {
                text.push_str(&format!("|at={}:{}", encode_b64(&it.path), it.added_at));
            }
            text.push('\n');
        }
        let _ = std::fs::write(boxes_file(), text);
    }

    unsafe fn load_boxes(&mut self) {
        let Ok(text) = std::fs::read_to_string(boxes_file()) else {
            return;
        };
        let mut junk_dropped = false;
        for line in text.lines() {
            let parts: Vec<&str> = line.split('|').collect();
            if parts.len() < 6 || parts[0] != "BOX" {
                continue;
            }
            let title = decode_b64(parts[1]).unwrap_or_else(|| "桌面格子".to_string());
            let x = parts[2].parse::<i32>().unwrap_or(60);
            let y = parts[3].parse::<i32>().unwrap_or(60);
            let w = parts[4].parse::<i32>().unwrap_or(self.px(DEFAULT_W_DIP)).max(self.px(MIN_W_DIP));
            let h = parts[5].parse::<i32>().unwrap_or(self.px(DEFAULT_H_DIP)).max(self.px(MIN_H_DIP));
            let mut sort_mode: u8 = 5;
            let mut sort_desc = false;
            let mut locked = false;
            let mut icon_size: u8 = 1;
            let mut kind: u8 = 0;
            let mut group: u8 = 0;
            let mut arranged = false;
            let mut tab_order: [u8; 3] = [0, 1, 2];
            let mut map_root = String::new();
            let mut at_map: HashMap<String, u64> = HashMap::new();
            let mut pin_paths: Vec<String> = Vec::new();
            let mut extras: Vec<String> = Vec::new();
            let mut paths: Vec<String> = Vec::new();
            let mut in_opt = false;
            for p in parts.iter().skip(6) {
                if *p == "OPT" {
                    in_opt = true;
                    continue;
                }
                if in_opt {
                    if let Some(v) = p.strip_prefix("sort=") {
                        sort_mode = v.parse::<u8>().unwrap_or(0).min(5);
                    } else if let Some(v) = p.strip_prefix("desc=") {
                        sort_desc = v == "1";
                    } else if let Some(v) = p.strip_prefix("locked=") {
                        locked = v == "1";
                    } else if let Some(v) = p.strip_prefix("size=") {
                        icon_size = v.parse::<u8>().unwrap_or(1).min(2);
                    } else if let Some(v) = p.strip_prefix("kind=") {
                        kind = v.parse::<u8>().unwrap_or(0).min(6);
                    } else if let Some(v) = p.strip_prefix("grp=") {
                        group = v.parse::<u8>().unwrap_or(0).min(2);
                    } else if let Some(v) = p.strip_prefix("map=") {
                        if let Some(dir) = decode_b64(v) {
                            map_root = dir;
                        }
                    } else if let Some(v) = p.strip_prefix("pin=") {
                        if let Some(path) = decode_b64(v) {
                            if !pin_paths.iter().any(|x| x.eq_ignore_ascii_case(&path)) {
                                pin_paths.push(path);
                            }
                        }
                    } else if let Some(v) = p.strip_prefix("extra=") {
                        if let Some(path) = decode_b64(v) {
                            if !extras.iter().any(|x: &String| x.eq_ignore_ascii_case(&path)) {
                                extras.push(path);
                            }
                        }
                    } else if let Some(v) = p.strip_prefix("arr=") {
                        arranged = v == "1";
                    } else if let Some(v) = p.strip_prefix("tord=") {
                        let d: Vec<u8> = v
                            .bytes()
                            .filter(|c| (b'0'..=b'3').contains(c))
                            .map(|c| c - b'0')
                            .collect();
                        if d.len() == 3 {
                            let mut seen = [false; 3];
                            let ok = d.iter().all(|&x| x < 3 && !seen[x as usize] && { seen[x as usize] = true; true });
                            if ok {
                                tab_order = [d[0], d[1], d[2]];
                            }
                        }
                    } else if let Some(v) = p.strip_prefix("at=") {
                        if let Some((b64p, ts)) = v.split_once(':') {
                            if let Some(path) = decode_b64(b64p) {
                                at_map.insert(path.to_lowercase(), ts.parse::<u64>().unwrap_or(0));
                            }
                        }
                    }
                    continue;
                }
                if let Some(path) = decode_b64(p) {
                    paths.push(path);
                }
            }
            let icon_px = self.px(icon_dip_for_size(icon_size));
            let mut items = Vec::new();
            let mut valid_paths: Vec<String> = Vec::new();
            for path in paths {
                if is_junk_item_name(&path) {
                    junk_dropped = true;
                    continue;
                }
                if Path::new(&path).exists() {
                    valid_paths.push(path);
                }
            }
            let mut loaded_icons = load_icons_parallel(&valid_paths, icon_px);
            for path in valid_paths {
                let lowp = path.to_lowercase();
                let (name, icon) = loaded_icons
                    .remove(&lowp)
                    .unwrap_or_else(|| (basename(&path), Vec::new()));
                let pinned = pin_paths.iter().any(|x| x.eq_ignore_ascii_case(&path));
                let mut added_at = *at_map.get(&lowp).unwrap_or(&0);
                if added_at == 0 {
                    added_at = item_add_time(&path);
                }
                items.push(BoxItem { path, name, icon, pinned, added_at, disp_name: String::new(), disp_w: 0 });
            }
            self.boxes.push(BoxState {
                hwnd: null_mut(),
                x,
                y,
                w,
                h,
                title,
                items,
                locked,
                sort_mode,
                sort_desc,
                arranged,
                icon_size,
                kind,
                group,
                tab_order,
                tab_anim_x: [0.0; 3],
                tab_anim_init: false,
                tab_dragging: false,
                tab_drag_group: 0,
                tab_drag_grab: 0,
                tab_anim_last_ms: 0,
                drag_start_ms: 0,
                map_root,
                map_sub: String::new(),
                scroll: 0,
                scroll_show_until: 0,
                grip_hover: false,
                hover: None,
                multi_sel: Vec::new(),
                sel_anchor: None,
                sel_flash_until: 0,
                extra_items: extras,
                pin_paths,
                notice_start: 0,
                drop_target: None,
                drop_box_hover: false,
                browse: None,
                marquee: None,
                drag_mode: 0,
                drag_off: (0, 0),
                drag_from: 0,
                resize_cursor: (0, 0),
                resize_size: (0, 0),
                glass: GlassRenderer::new(),
                last_render: 0,
            });
        }
        // 一次性把默认排序（手动/未手动排过的格子）切到「最近点击」
        let sort_migrated = !crate::read_cfg_flag("DESKORG_SORT_RECENT", false);
        if sort_migrated {
            for b in self.boxes.iter_mut() {
                if b.sort_mode == 0 && !b.arranged {
                    b.sort_mode = 5;
                    b.sort_desc = false;
                }
            }
            crate::write_cfg_flag("DESKORG_SORT_RECENT", true);
        }
        for i in 0..self.boxes.len() {
            self.reorder_box(i);
        }
        let migrated = self.migrate_kind_boxes();
        if junk_dropped || migrated || sort_migrated {
            self.persist();
        }
    }

    /// 旧格式迁移：把独立的 文档(2)/图片(3)/其他(4) 自动格合并为一个「其他」综合格（kind==5，标签切换 文档/图片/其他）
    fn migrate_kind_boxes(&mut self) -> bool {
        let old_idx: Vec<usize> = self
            .boxes
            .iter()
            .enumerate()
            .filter(|(_, b)| (2..=4).contains(&b.kind))
            .map(|(i, _)| i)
            .collect();
        if old_idx.is_empty() {
            return false;
        }
        let ti = match self.boxes.iter().position(|b| b.kind == 5) {
            Some(i) => i,
            None => {
                let pick = old_idx
                    .iter()
                    .copied()
                    .find(|&i| self.boxes[i].title.contains("其他"))
                    .unwrap_or(old_idx[0]);
                let old_kind = self.boxes[pick].kind;
                self.boxes[pick].kind = 5;
                self.boxes[pick].group = match old_kind {
                    2 => 0,
                    _ => 2,
                };
                self.boxes[pick].title = "其他".to_string();
                pick
            }
        };
        for &i in old_idx.iter().rev() {
            if i != ti {
                self.boxes.remove(i);
            }
        }
        true
    }

    unsafe fn create_window_for(&mut self, idx: usize) {
        if idx >= self.boxes.len() {
            return;
        }
        let owner = find_desktop_host();
        let (x, y, w, h, title) = {
            let b = &self.boxes[idx];
            (b.x, b.y, b.w, b.h, b.title.clone())
        };
        let cls = wide(BOX_CLASS);
        let wt = wide(&title);
        let hwnd = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOOLWINDOW,
            cls.as_ptr(),
            wt.as_ptr(),
            WS_POPUP,
            x,
            y,
            w,
            h,
            null_mut(),
            null_mut(),
            self.hinst,
            null_mut(),
        );
        if hwnd.is_null() {
            crate::log(&format!("创建桌面格子窗口失败 err={}", GetLastError()));
            return;
        }
        if !owner.is_null() {
            SetWindowLongPtrW(hwnd, GWLP_HWNDPARENT, owner as isize);
        }
        crate::disable_dwm_frame(hwnd);
        DragAcceptFiles(hwnd, 1);
        self.boxes[idx].hwnd = hwnd;
        self.render_box(idx);
        ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        SetWindowPos(
            hwnd,
            HWND_BOTTOM,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        );
    }

    unsafe fn create_all(&mut self) {
        for i in 0..self.boxes.len() {
            if self.boxes[i].hwnd.is_null() || IsWindow(self.boxes[i].hwnd) == 0 {
                self.create_window_for(i);
            }
        }
    }

    unsafe fn destroy_window(&mut self, idx: usize) {
        let hwnd = self.boxes[idx].hwnd;
        self.boxes[idx].hwnd = null_mut();
        if !hwnd.is_null() && IsWindow(hwnd) != 0 {
            DestroyWindow(hwnd);
        }
    }

    unsafe fn refresh_all_zorder(&self) {
        for b in &self.boxes {
            if !b.hwnd.is_null() && IsWindow(b.hwnd) != 0 {
                SetWindowPos(
                    b.hwnd,
                    HWND_BOTTOM,
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                );
            }
        }
    }

    unsafe fn add_item_path(&mut self, idx: usize, path: String) -> bool {
        if idx >= self.boxes.len() || path.trim().is_empty() {
            return false;
        }
        if !Path::new(&path).exists() || is_junk_item_name(&path) {
            return false;
        }
        let low = path.to_lowercase();
        if self
            .boxes
            .iter()
            .any(|b| b.items.iter().any(|it| it.path.to_lowercase() == low))
        {
            return false;
        }
        let icon_px = self.px(icon_dip_for_size(self.boxes[idx].icon_size));
        let (name, icon) = load_item_icon(&path, icon_px);
        let added_at = item_add_time(&path);
        self.boxes[idx].items.push(BoxItem {
            path,
            name,
            icon,
            pinned: false,
            added_at,
            disp_name: String::new(),
            disp_w: 0,
        });
        if self.unboxed.remove(&low) {
            self.persist_unboxed();
        }
        true
    }

    unsafe fn add_paths(&mut self, idx: usize, paths: Vec<String>) {
        let mut added = false;
        for p in paths {
            if self.add_item_path(idx, p) {
                added = true;
            }
        }
        if added {
            self.reorder_box(idx);
            self.persist();
            self.render_box(idx);
        }
    }

    unsafe fn add_pick_files(&mut self, idx: usize) {
        if idx >= self.boxes.len() {
            return;
        }
        let hwnd = self.boxes[idx].hwnd;
        let paths = pick_files_dialog(hwnd);
        if !paths.is_empty() {
            self.add_paths(idx, paths);
        }
    }

    unsafe fn add_pick_folder(&mut self, idx: usize) {
        if idx >= self.boxes.len() {
            return;
        }
        let hwnd = self.boxes[idx].hwnd;
        if let Some(dir) = pick_folder_dialog(hwnd, None) {
            self.add_paths(idx, vec![dir]);
        }
    }

    /// 格子对应的真实磁盘目录：浏览中→当前目录；映射格→当前映射目录；其它格→格内项目共同父目录，否则桌面目录
    unsafe fn box_real_dir(&self, idx: usize) -> String {
        let Some(b) = self.boxes.get(idx) else {
            return String::new();
        };
        if let Some(br) = &b.browse {
            return br.cur.clone();
        }
        if b.kind == 6 {
            return if !b.map_sub.is_empty() {
                b.map_sub.clone()
            } else {
                b.map_root.clone()
            };
        }
        let mut common: Option<String> = None;
        let mut mixed = false;
        for it in &b.items {
            let ps = Path::new(&it.path)
                .parent()
                .map(|p| p.to_string_lossy().trim_end_matches(['\\', '/']).to_string())
                .unwrap_or_default();
            if ps.is_empty() {
                continue;
            }
            match &common {
                None => common = Some(ps),
                Some(c) if c.eq_ignore_ascii_case(&ps) => {}
                Some(_) => {
                    mixed = true;
                    break;
                }
            }
        }
        if !mixed {
            if let Some(dir) = common {
                if Path::new(&dir).is_dir() {
                    return dir;
                }
            }
        }
        desktop_dirs()
            .into_iter()
            .next()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_default()
    }

    unsafe fn select_box_item_path(&mut self, idx: usize, low: &str) {
        if idx >= self.boxes.len() {
            return;
        }
        if let Some(ii) = self.boxes[idx]
            .items
            .iter()
            .position(|it| it.path.to_lowercase() == low)
        {
            let now = GetTickCount64();
            self.boxes[idx].multi_sel = vec![low.to_string()];
            self.boxes[idx].sel_anchor = Some(ii);
            self.boxes[idx].sel_flash_until = now + SEL_FLASH_MS;
            self.boxes[idx].hover = None;
            self.scroll_box_to_item(idx, ii);
        }
    }

    /// 新建项目后延迟进入内联重命名（等菜单关闭/前台激活恢复完成）
    unsafe fn schedule_item_rename(&mut self, idx: usize, low: &str) {
        if idx >= self.boxes.len() {
            return;
        }
        let Some(ii) = self.boxes[idx]
            .items
            .iter()
            .position(|it| it.path.to_lowercase() == low)
        else {
            return;
        };
        let hwnd = self.boxes[idx].hwnd;
        if !hwnd.is_null() && IsWindow(hwnd) != 0 {
            SetTimer(hwnd, RENAME_TIMER_ITEM_BASE + ii, 80, null());
        }
    }

    /// 在格子对应的真实目录里新建文件夹（格子标题栏右键）
    unsafe fn create_folder_in_box(&mut self, idx: usize) {
        if idx >= self.boxes.len() {
            return;
        }
        let dir = self.box_real_dir(idx);
        if dir.is_empty() || !Path::new(&dir).is_dir() {
            crate::show_tip(
                "无法确定该格子对应的实际文件夹位置。",
                "新建文件夹",
                self.scale,
                self.dpi,
            );
            return;
        }
        let dir_path = Path::new(&dir);
        let mut name = "新建文件夹".to_string();
        let mut seq = 2;
        while dir_path.join(&name).exists() && seq < 1000 {
            name = format!("新建文件夹 ({})", seq);
            seq += 1;
        }
        let new_path = dir_path.join(&name);
        if std::fs::create_dir(&new_path).is_err() {
            crate::show_tip(
                &format!("无法新建文件夹（错误码 {}）", GetLastError()),
                "新建文件夹",
                self.scale,
                self.dpi,
            );
            return;
        }
        let new_s = new_path.to_string_lossy().to_string();
        let new_low = new_s.to_lowercase();
        let dir_low = dir.trim_end_matches(['\\', '/']).to_lowercase();
        let is_desktop = Self::desktop_roots_lower().iter().any(|r| *r == dir_low);
        crate::log(&format!("桌面整理: 新建文件夹 {}", new_s));

        if self.boxes[idx].browse.is_some() {
            let cur = self.boxes[idx]
                .browse
                .as_ref()
                .map(|br| br.cur.clone())
                .unwrap_or_default();
            let paths = self.browse_dir_paths(idx, &cur);
            self.sync_box_items_from(idx, &paths);
            self.reorder_box(idx);
            self.select_box_item_path(idx, &new_low);
            self.persist();
            self.render_box(idx);
            self.schedule_item_rename(idx, &new_low);
            return;
        }
        if self.boxes[idx].kind == 6 {
            self.sync_mapped_box(idx);
            self.reorder_box(idx);
            self.select_box_item_path(idx, &new_low);
            self.persist();
            self.render_box(idx);
            self.schedule_item_rename(idx, &new_low);
            return;
        }
        if self.add_item_path(idx, new_s.clone()) {
            if self.boxes[idx].kind != 0 {
                self.mark_auto_pin(idx, &new_s);
            } else if is_desktop {
                // 手动格在桌面新建时记入排除表，避免同时被自动收集格重复收录
                self.unboxed.insert(new_low.clone());
            }
            if is_desktop {
                self.persist_unboxed();
                self.dicon_sig = 0;
                self.refresh_dicons();
            }
            self.reorder_box(idx);
            self.select_box_item_path(idx, &new_low);
            self.persist();
            self.render_box(idx);
            self.schedule_item_rename(idx, &new_low);
        }
    }


    unsafe fn set_box_group(&mut self, idx: usize, gi: u8) {
        if idx >= self.boxes.len() {
            return;
        }
        if self.boxes[idx].browse.is_some() {
            self.exit_box_browse(idx);
        }
        if self.boxes[idx].group == gi {
            return;
        }
        self.boxes[idx].group = gi.min(2);
        self.boxes[idx].scroll = 0;
        self.sync_auto_boxes();
        self.reorder_box(idx);
        self.persist();
        self.render_box(idx);
    }

    unsafe fn set_box_kind(&mut self, idx: usize, kind: u8) {
        if idx >= self.boxes.len() {
            return;
        }
        if self.boxes[idx].browse.is_some() {
            self.exit_box_browse(idx);
        }
        if kind == 6 {
            self.choose_map_folder(idx);
            return;
        }
        self.boxes[idx].kind = kind;
        if kind == 5 {
            self.boxes[idx].group = self.boxes[idx].group.min(2);
        } else {
            self.boxes[idx].group = 0;
        }
        self.boxes[idx].map_root.clear();
        self.boxes[idx].map_sub.clear();
        if kind != 0 {
            self.sync_auto_boxes();
        }
        self.reorder_box(idx);
        self.persist();
        self.render_box(idx);
    }

    /// 按目标路径集合同步某个格子的项目（保留仍在集合内的项目与图钉状态）
    unsafe fn sync_box_items_from(&mut self, idx: usize, want: &[String]) -> bool {
        if idx >= self.boxes.len() {
            return false;
        }
        let icon_px = self.px(icon_dip_for_size(self.boxes[idx].icon_size));
        let want_lower: HashSet<String> = want.iter().map(|p| p.to_lowercase()).collect();
        let before_len = self.boxes[idx].items.len();
        self.boxes[idx]
            .items
            .retain(|it| want_lower.contains(&it.path.to_lowercase()));
        let mut changed = self.boxes[idx].items.len() != before_len;
        let have: HashSet<String> = self
            .boxes[idx]
            .items
            .iter()
            .map(|it| it.path.to_lowercase())
            .collect();
        for p in want {
            if have.contains(&p.to_lowercase()) {
                continue;
            }
            if Path::new(p).exists() {
                let (name, icon) = load_item_icon(p, icon_px);
                let added_at = item_add_time(p);
                let pinned = self.boxes[idx]
                    .pin_paths
                    .iter()
                    .any(|pp| pp.eq_ignore_ascii_case(p));
                self.boxes[idx].items.push(BoxItem {
                    path: p.clone(),
                    name,
                    icon,
                    pinned,
                    added_at,
                    disp_name: String::new(),
                    disp_w: 0,
                });
                changed = true;
            }
        }
        changed
    }

    unsafe fn dicon_order_file() -> PathBuf {
        boxes_file().with_file_name("玻璃小组件.dicons")
    }

    /// 读取桌面图标手动调整表（每行 `b64(路径)|槽位下标`）；兼容旧版 `路径|x|y` 固定坐标与整表顺序文件
    unsafe fn load_dicon_manual(&mut self) {
        if self.dicon_manual_loaded {
            return;
        }
        self.dicon_manual_loaded = true;
        let Ok(text) = std::fs::read_to_string(Self::dicon_order_file()) else {
            return;
        };
        let mut migrated = false;
        let mut legacy_abs: Vec<(String, i32, i32)> = Vec::new();
        let mut old_full: Vec<String> = Vec::new();
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() {
                continue;
            }
            let parts: Vec<&str> = line.split('|').collect();
            let Some(p) = decode_b64(parts[0]) else { continue };
            let low = p.to_lowercase();
            if parts.len() == 1 {
                old_full.push(low);
            } else if parts.len() == 2 {
                if let Ok(slot) = parts[1].parse::<i32>() {
                    self.dicon_manual.insert(low, slot.max(0));
                    migrated = true;
                }
            } else if let (Ok(x), Ok(y)) = (parts[1].parse::<i32>(), parts[2].parse::<i32>()) {
                legacy_abs.push((low, x, y));
            }
        }
        if !legacy_abs.is_empty() {
            let (ox, oy, cw, ch, cols, rows) = self.dicon_grid(0, 0);
            legacy_abs.sort_by_key(|(_, x, y)| (*y, *x));
            for (p, x, y) in legacy_abs {
                let col = (((x - ox) as f64 / cw as f64).round() as i32).clamp(0, cols - 1);
                let row = (((y - oy) as f64 / ch as f64).round() as i32).clamp(0, rows - 1);
                self.dicon_manual.insert(p, col * rows + row);
            }
            migrated = true;
        }
        if !old_full.is_empty() {
            self.migrate_dicon_full_order(&old_full);
            migrated = true;
        }
        if migrated {
            self.persist_dicon_manual();
        }
    }

    /// 旧版整表顺序迁移：只有不在创建时间默认顺序中的项才记成手动槽位，其余恢复按创建时间自动排列
    unsafe fn migrate_dicon_full_order(&mut self, file_order: &[String]) {
        let base = self.dicon_base_paths();
        let rank: HashMap<String, usize> = base
            .iter()
            .enumerate()
            .map(|(i, p)| (p.to_lowercase(), i))
            .collect();
        let seq: Vec<(String, usize)> = file_order
            .iter()
            .filter_map(|low| rank.get(low).map(|&r| (low.clone(), r)))
            .collect();
        let n = seq.len();
        if n == 0 {
            return;
        }
        let mut dp = vec![1usize; n];
        let mut prev = vec![usize::MAX; n];
        let mut best_end = 0usize;
        for i in 0..n {
            for j in 0..i {
                if seq[j].1 < seq[i].1 && dp[j] + 1 > dp[i] {
                    dp[i] = dp[j] + 1;
                    prev[i] = j;
                }
            }
            if dp[i] > dp[best_end] {
                best_end = i;
            }
        }
        let mut keep = vec![false; n];
        let mut cur = best_end;
        loop {
            keep[cur] = true;
            if prev[cur] == usize::MAX {
                break;
            }
            cur = prev[cur];
        }
        for (i, (low, _)) in seq.iter().enumerate() {
            if !keep[i] {
                self.dicon_manual.insert(low.clone(), i as i32);
            }
        }
    }

    unsafe fn persist_dicon_manual(&self) {
        let mut text = String::new();
        let mut entries: Vec<(&String, &i32)> = self.dicon_manual.iter().collect();
        entries.sort_by(|a, b| a.1.cmp(b.1).then(a.0.cmp(b.0)));
        for (p, slot) in entries {
            text.push_str(&encode_b64(p));
            text.push('|');
            text.push_str(&slot.to_string());
            text.push('\n');
        }
        let _ = std::fs::write(Self::dicon_order_file(), text);
    }

    unsafe fn restore_legacy_hidden(&mut self) {
        let list: Vec<String> = self.hidden_paths.iter().cloned().collect();
        for low in list {
            let w = wide(&low);
            let attrs = GetFileAttributesW(w.as_ptr());
            if attrs != INVALID_FILE_ATTRIBUTES && (attrs & FILE_ATTRIBUTE_HIDDEN) != 0 {
                SetFileAttributesW(w.as_ptr(), attrs & !FILE_ATTRIBUTE_HIDDEN);
            }
        }
        self.hidden_paths.clear();
        let _ = std::fs::write(Self::hidden_file_path(), "");
    }

    unsafe fn destroy_dicon_wins(&mut self) {
        for w in self.dicon_wins.drain(..) {
            if !w.hwnd.is_null() && IsWindow(w.hwnd) != 0 {
                DestroyWindow(w.hwnd);
            }
        }
    }

    fn box_at_point(&self, pt: POINT) -> Option<usize> {
        for (i, b) in self.boxes.iter().enumerate() {
            if b.kind == 6 {
                continue;
            }
            if pt.x >= b.x && pt.x < b.x + b.w && pt.y >= b.y && pt.y < b.y + b.h {
                return Some(i);
            }
        }
        None
    }

    /// 拖入自动收集格的项目记为手动固定项，防止自动同步清掉或因分类不同在别处重复
    fn mark_auto_pin(&mut self, box_idx: usize, path: &str) {
        let Some(b) = self.boxes.get_mut(box_idx) else {
            return;
        };
        if b.kind == 0 || b.kind == 6 {
            return;
        }
        if !b.extra_items.iter().any(|x| x.eq_ignore_ascii_case(path)) {
            b.extra_items.push(path.to_string());
        }
        self.unboxed.insert(path.to_lowercase());
    }

    /// 桌面图标网格参数：(起点x, 起点y, 格宽, 格高, 列数, 行数)
    unsafe fn dicon_grid(&self, cx: i32, cy: i32) -> (i32, i32, i32, i32, i32, i32) {
        let (_, work) = crate::monitor_rect_from_point(cx, cy);
        let cw = self.px(DICON_W_DIP).max(40);
        let ch = self.px(DICON_H_DIP).max(40);
        let margin = self.px(DICON_MARGIN_DIP);
        let ox = work.left + margin;
        let oy = work.top + margin;
        let cols = ((work.right - margin - ox) / cw).max(1);
        let rows = ((work.bottom - margin - oy) / ch).max(1);
        (ox, oy, cw, ch, cols, rows)
    }

    /// 点 (cx, cy)（图标中心）对应的最近网格格位左上角
    unsafe fn dicon_cell_at(&self, cx: i32, cy: i32) -> (i32, i32) {
        let (ox, oy, cw, ch, cols, rows) = self.dicon_grid(cx, cy);
        let col = (((cx - cw / 2 - ox) as f64 / cw as f64).round() as i32).clamp(0, cols - 1);
        let row = (((cy - ch / 2 - oy) as f64 / ch as f64).round() as i32).clamp(0, rows - 1);
        (ox + col * cw, oy + row * ch)
    }

    /// 桌面自绘图标的基础列表：已进格子/自动隐藏的排除，回收站置顶，其余按创建时间
    unsafe fn dicon_base_paths(&self) -> Vec<String> {
        let mut boxed: HashSet<String> = HashSet::new();
        for b in &self.boxes {
            for it in &b.items {
                boxed.insert(it.path.to_lowercase());
            }
            if let Some(br) = &b.browse {
                for it in &br.saved_items {
                    boxed.insert(it.path.to_lowercase());
                }
            }
        }
        let has_dir_auto = self.boxes.iter().any(|b| b.kind == 1);
        let has_combo = self.boxes.iter().any(|b| b.kind == 5);
        let all = collect_desktop_icon_paths();
        let mut rest: Vec<String> = all
            .into_iter()
            .filter(|p| {
                let low = p.to_lowercase();
                if boxed.contains(&low) {
                    return false;
                }
                // 手动从格子拖出/移除的项必须显示在桌面，不再按自动格分类隐藏
                if self.unboxed.contains(&low) {
                    return true;
                }
                let ext = Path::new(p)
                    .extension()
                    .and_then(|e| e.to_str())
                    .map(|e| e.to_lowercase())
                    .unwrap_or_default();
                if matches!(ext.as_str(), "lnk" | "url") {
                    return true;
                }
                let cat = classify_desktop_path(p);
                if has_dir_auto && cat == 1 {
                    return false;
                }
                if has_combo && matches!(cat, 2 | 7 | 4) {
                    return false;
                }
                true
            })
            .collect();
        rest.sort_by_key(|p| item_created_time(p));
        rest.insert(0, RECYCLE_PATH.to_string());
        rest
    }

    /// 合并排布顺序：自动图标始终按创建时间升序（基础列表顺序），仅手动调整过的图标固定在其槽位
    fn merge_dicon_order(&self, base: Vec<String>, manual: &HashMap<String, i32>) -> Vec<String> {
        let n = base.len();
        if n == 0 {
            return Vec::new();
        }
        let mut pinned: Vec<(i32, usize, String)> = Vec::new();
        let mut pinned_low: HashSet<String> = HashSet::new();
        for (rank, p) in base.iter().enumerate() {
            let low = p.to_lowercase();
            if let Some(&slot) = manual.get(&low) {
                pinned.push((slot.max(0), rank, p.clone()));
                pinned_low.insert(low);
            }
        }
        pinned.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)));
        let mut out: Vec<Option<String>> = vec![None; n];
        let m = pinned.len();
        for (k, (slot, _, p)) in pinned.iter().enumerate() {
            let max_pos = n - (m - k);
            let mut pos = (*slot).clamp(0, max_pos as i32) as usize;
            while pos < n && out[pos].is_some() {
                pos += 1;
            }
            if pos >= n {
                let mut q = max_pos;
                while q > 0 && out[q].is_some() {
                    q -= 1;
                }
                pos = q;
            }
            out[pos] = Some(p.clone());
        }
        let mut autos = base
            .into_iter()
            .filter(|p| !pinned_low.contains(&p.to_lowercase()));
        for slot in out.iter_mut() {
            if slot.is_none() {
                if let Some(p) = autos.next() {
                    *slot = Some(p);
                }
            }
        }
        out.into_iter().flatten().collect()
    }

    /// 紧凑网格排布：按列从上到下填满，返回 (路径, 左上角 x, y)
    unsafe fn dicon_layout_positions(&self, paths: &[String]) -> Vec<(String, i32, i32)> {
        let (ox, oy, cw, ch, cols, rows) = self.dicon_grid(0, 0);
        let rows = rows.max(1) as usize;
        let max_cells = (cols.max(1) as usize) * rows;
        paths
            .iter()
            .take(max_cells)
            .enumerate()
            .map(|(i, p)| {
                let col = (i / rows) as i32;
                let row = (i % rows) as i32;
                (p.clone(), ox + col * cw, oy + row * ch)
            })
            .collect()
    }

    /// 计算桌面图标排布（创建时间默认顺序 + 手动调整槽位 + 紧凑网格），不改动 self 状态
    unsafe fn compute_dicon_order(&self, manual: &HashMap<String, i32>) -> Vec<(String, i32, i32)> {
        let base = self.dicon_base_paths();
        let ordered = self.merge_dicon_order(base, manual);
        self.dicon_layout_positions(&ordered)
    }

    /// 落点格位在当前排布中的目标顺序下标
    unsafe fn dicon_target_index(&self, cx: i32, cy: i32, len: usize) -> usize {
        if len == 0 {
            return 0;
        }
        let (ox, oy, cw, ch, cols, rows) = self.dicon_grid(cx, cy);
        let col = (((cx - cw / 2 - ox) as f64 / cw as f64).round() as i32).clamp(0, cols - 1);
        let row = (((cy - ch / 2 - oy) as f64 / ch as f64).round() as i32).clamp(0, rows - 1);
        ((col * rows + row).max(0) as usize).min(len - 1)
    }

    /// 把 path 固定到 target 槽位（其余手动图标的槽位顺延），返回新的手动调整表
    fn dicon_manual_moved(
        manual: &HashMap<String, i32>,
        path_low: &str,
        target: usize,
    ) -> HashMap<String, i32> {
        let t = target as i32;
        let mut m = manual.clone();
        m.remove(path_low);
        for v in m.values_mut() {
            if *v >= t {
                *v += 1;
            }
        }
        m.insert(path_low.to_string(), t);
        m
    }

    /// 拖动中自动让位：按拖动图标当前目标格实时重算排布，其它图标顺延让出/补上空位（拖动图标本身跟手不动）
    unsafe fn preview_dicon_yield(&mut self, drag_idx: usize, cx: i32, cy: i32) {
        let Some(drag_path) = self.dicon_wins.get(drag_idx).map(|w| w.path.to_lowercase()) else {
            return;
        };
        let cur = self.compute_dicon_order(&self.dicon_manual);
        let target = self.dicon_target_index(cx, cy, cur.len());
        let manual = Self::dicon_manual_moved(&self.dicon_manual, &drag_path, target);
        let layout = self.compute_dicon_order(&manual);
        for (path, x, y) in layout {
            if path.eq_ignore_ascii_case(&drag_path) {
                continue;
            }
            if let Some(w) = self.dicon_wins.iter_mut().find(|w| w.path.eq_ignore_ascii_case(&path)) {
                if w.x != x || w.y != y {
                    w.x = x;
                    w.y = y;
                    SetWindowPos(
                        w.hwnd,
                        null_mut(),
                        x,
                        y,
                        0,
                        0,
                        SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
                    );
                }
            }
        }
    }

    /// 桌面图标松手落位（自动补位）：把拖动图标固定到落点格位，其余图标按创建时间顺延补位。
    /// from 为拖动前图标左上角，None 表示新拖出到桌面的项目。
    unsafe fn place_dicon_drop(
        &mut self,
        path_low: String,
        cx: i32,
        cy: i32,
        from: Option<(i32, i32)>,
    ) {
        let cw = self.px(DICON_W_DIP).max(40);
        let ch = self.px(DICON_H_DIP).max(40);
        let from_cell = from.map(|(fx, fy)| self.dicon_cell_at(fx + cw / 2, fy + ch / 2));
        let target_cell = self.dicon_cell_at(cx, cy);
        if let Some(fc) = from_cell {
            if fc == target_cell {
                // 原地松手：恢复原排布并吸附回原格
                self.dicon_sig = 0;
                self.refresh_dicons();
                return;
            }
        }
        let cur = self.compute_dicon_order(&self.dicon_manual);
        let target = self.dicon_target_index(cx, cy, cur.len());
        self.dicon_manual = Self::dicon_manual_moved(&self.dicon_manual, &path_low, target);
        self.persist_dicon_manual();
        self.dicon_sig = 0;
        self.refresh_dicons();
    }

    /// 多个图标一起拖到桌面：整组固定在落点开始的连续槽位
    unsafe fn place_dicon_group_drop(&mut self, paths: &[String], cx: i32, cy: i32) {
        if paths.is_empty() {
            return;
        }
        let cur = self.compute_dicon_order(&self.dicon_manual);
        let len = cur.len();
        let max_start = len.saturating_sub(paths.len());
        let target = self.dicon_target_index(cx, cy, len.max(1)).min(max_start);
        let count = paths.len() as i32;
        let mut m = self.dicon_manual.clone();
        for v in m.values_mut() {
            if *v >= target as i32 {
                *v += count;
            }
        }
        for (i, p) in paths.iter().enumerate() {
            m.insert(p.to_lowercase(), target as i32 + i as i32);
        }
        self.dicon_manual = m;
        self.persist_dicon_manual();
        self.dicon_sig = 0;
        self.refresh_dicons();
    }

    /// 右键「恢复自动整理位置」：移除手动调整，图标回到按创建时间的默认位置
    unsafe fn restore_dicon_default_pos(&mut self, path_low: &str) {
        if self.dicon_manual.remove(path_low).is_some() {
            self.persist_dicon_manual();
            self.dicon_sig = 0;
            self.refresh_dicons();
        }
    }

    fn dicon_ordered_paths(&self) -> Vec<String> {
        let mut v: Vec<(i32, i32, String)> = self
            .dicon_wins
            .iter()
            .map(|w| (w.x, w.y, w.path.to_lowercase()))
            .collect();
        v.sort();
        v.into_iter().map(|(_, _, p)| p).collect()
    }

    unsafe fn apply_dicon_selection(&mut self, sel: HashSet<String>) {
        if sel == self.dicon_sel {
            return;
        }
        let old = std::mem::replace(&mut self.dicon_sel, sel);
        let changed: Vec<usize> = self
            .dicon_wins
            .iter()
            .enumerate()
            .filter(|(_, w)| {
                let low = w.path.to_lowercase();
                old.contains(&low) != self.dicon_sel.contains(&low)
            })
            .map(|(i, _)| i)
            .collect();
        for i in changed {
            let ptr: *const DIconWin = &self.dicon_wins[i];
            self.render_dicon(&*ptr);
        }
    }

    unsafe fn select_dicon_by_click(&mut self, idx: usize) {
        let Some(path) = self.dicon_wins.get(idx).map(|w| w.path.to_lowercase()) else {
            return;
        };
        let ctrl = (GetAsyncKeyState(VK_CONTROL) as u16 & 0x8000) != 0;
        let shift = (GetAsyncKeyState(VK_SHIFT) as u16 & 0x8000) != 0;
        if shift {
            if let Some(anchor) = self.dicon_sel_anchor.clone() {
                let order = self.dicon_ordered_paths();
                if let (Some(a), Some(b)) = (
                    order.iter().position(|p| *p == anchor),
                    order.iter().position(|p| *p == path),
                ) {
                    let (lo, hi) = if a <= b { (a, b) } else { (b, a) };
                    let range: HashSet<String> = order[lo..=hi].iter().cloned().collect();
                    let sel = if ctrl {
                        let mut s = self.dicon_sel.clone();
                        s.extend(range);
                        s
                    } else {
                        range
                    };
                    self.apply_dicon_selection(sel);
                    return;
                }
            }
        }
        if ctrl {
            let mut sel = self.dicon_sel.clone();
            if !sel.remove(&path) {
                sel.insert(path.clone());
            }
            self.dicon_sel_anchor = Some(path);
            self.apply_dicon_selection(sel);
        } else if self.dicon_sel.len() == 1 && self.dicon_sel.contains(&path) {
        } else {
            let mut sel = HashSet::new();
            sel.insert(path.clone());
            self.dicon_sel_anchor = Some(path);
            self.apply_dicon_selection(sel);
        }
    }

    unsafe fn ensure_marquee_window(&mut self) -> HWND {
        if !self.marquee_hwnd.is_null() && IsWindow(self.marquee_hwnd) != 0 {
            return self.marquee_hwnd;
        }
        let cls = wide(MARQUEE_CLASS);
        let title = wide("");
        let hwnd = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE,
            cls.as_ptr(),
            title.as_ptr(),
            WS_POPUP,
            0,
            0,
            1,
            1,
            null_mut(),
            null_mut(),
            self.hinst,
            null_mut(),
        );
        if hwnd.is_null() {
            return null_mut();
        }
        crate::disable_dwm_frame(hwnd);
        self.marquee_hwnd = hwnd;
        hwnd
    }

    unsafe fn update_marquee_window(&mut self, x1: i32, y1: i32, x2: i32, y2: i32) {
        let hwnd = self.ensure_marquee_window();
        if hwnd.is_null() {
            return;
        }
        let w = (x2 - x1).max(1);
        let h = (y2 - y1).max(1);
        let mut content = vec![0u8; (w * h * 4) as usize];
        let prem = |c: u8, a: f32| -> u8 { (c as f32 * a).round().clamp(0.0, 255.0) as u8 };
        let fa = 0.16f32;
        let (fr, fg, fb) = (0x6Eu8, 0xA8u8, 0xFFu8);
        for px in content.chunks_exact_mut(4) {
            px[0] = prem(fb, fa);
            px[1] = prem(fg, fa);
            px[2] = prem(fr, fa);
            px[3] = prem(255, fa);
        }
        let bw = self.px(1.0).max(1);
        let ba = 0.9f32;
        for y in 0..h {
            for x in 0..w {
                if x < bw || y < bw || x >= w - bw || y >= h - bw {
                    let i = ((y * w + x) * 4) as usize;
                    content[i] = prem(fb, ba);
                    content[i + 1] = prem(fg, ba);
                    content[i + 2] = prem(fr, ba);
                    content[i + 3] = prem(255, ba);
                }
            }
        }
        let screen = GetDC(null_mut());
        if screen.is_null() {
            return;
        }
        let dc = CreateCompatibleDC(screen);
        ReleaseDC(null_mut(), screen);
        if dc.is_null() {
            return;
        }
        let bi = BITMAPINFOHEADER {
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
        let mut bits: *mut c_void = null_mut();
        let bmp = CreateDIBSection(dc, &bi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        if bmp.is_null() || bits.is_null() {
            if !bmp.is_null() {
                DeleteObject(bmp);
            }
            DeleteDC(dc);
            return;
        }
        let old = SelectObject(dc, bmp);
        std::ptr::copy_nonoverlapping(content.as_ptr(), bits as *mut u8, content.len());
        let dst = POINT { x: x1, y: y1 };
        let src = POINT { x: 0, y: 0 };
        let sz = SIZE { cx: w, cy: h };
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER,
            BlendFlags: 0,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA,
        };
        ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        SetWindowPos(
            hwnd,
            HWND_TOPMOST,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        );
        UpdateLayeredWindow(hwnd, null_mut(), &dst, &sz, dc, &src, 0, &blend, ULW_ALPHA);
        SelectObject(dc, old);
        DeleteObject(bmp);
        DeleteDC(dc);
    }

    unsafe fn hide_marquee_window(&mut self) {
        if !self.marquee_hwnd.is_null() && IsWindow(self.marquee_hwnd) != 0 {
            ShowWindow(self.marquee_hwnd, 0);
        }
    }

    unsafe fn ensure_drag_window(&mut self) -> HWND {
        if !self.drag_hwnd.is_null() && IsWindow(self.drag_hwnd) != 0 {
            return self.drag_hwnd;
        }
        let cls = wide(DRAG_CLASS);
        let title = wide("");
        let hwnd = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE,
            cls.as_ptr(),
            title.as_ptr(),
            WS_POPUP,
            0,
            0,
            1,
            1,
            null_mut(),
            null_mut(),
            self.hinst,
            null_mut(),
        );
        if hwnd.is_null() {
            return null_mut();
        }
        crate::disable_dwm_frame(hwnd);
        SetWindowDisplayAffinity(hwnd, WDA_EXCLUDEFROMCAPTURE);
        self.drag_hwnd = hwnd;
        hwnd
    }

    fn ghost_pos_for(&self, cur: POINT, gw: i32, gh: i32) -> (i32, i32) {
        let off = self.px(14.0);
        let (_, work) = unsafe { crate::monitor_rect_from_point(cur.x, cur.y) };
        let mut x = cur.x + off;
        if x + gw > work.right {
            x = cur.x - gw - off;
        }
        let x = x.clamp(work.left, (work.right - gw).max(work.left));
        let mut y = cur.y + off;
        if y + gh > work.bottom {
            y = cur.y - gh - off;
        }
        let y = y.clamp(work.top, (work.bottom - gh).max(work.top));
        (x, y)
    }

    unsafe fn show_drag_ghost(&mut self, box_idx: usize, item_idx: usize, count: usize) {
        if box_idx >= self.boxes.len() {
            return;
        }
        let (icon_sz, name, icon) = {
            let b = &self.boxes[box_idx];
            let icon_sz = self.px(icon_dip_for_size(b.icon_size));
            let Some(it) = b.items.get(item_idx) else {
                return;
            };
            (icon_sz, it.name.clone(), it.icon.clone())
        };
        let pad = self.px(9.0);
        let label_h = self.px(21.0);
        let gw = (icon_sz + pad * 2).max(self.px(88.0));
        let gh = pad + icon_sz + self.px(3.0) + label_h + self.px(6.0);
        let mut content = vec![0u8; (gw * gh * 4) as usize];
        let radius = self.px(12.0) as f32;
        blend_round_rect(
            &mut content,
            gw,
            gh,
            0.0,
            0.0,
            gw as f32,
            gh as f32,
            radius,
            (0x1B, 0x21, 0x31),
            0.72,
        );
        blend_round_ring(
            &mut content,
            gw,
            gh,
            1.0,
            1.0,
            gw as f32 - 1.0,
            gh as f32 - 1.0,
            (radius - 1.0).max(1.0),
            self.px(1.5).max(1) as f32,
            (0xBF, 0xD4, 0xFF),
            0.42,
        );
        let ix = (gw - icon_sz) / 2;
        let iy = pad;
        blend_icon_content(&mut content, gw, gh, &icon, icon_sz, ix, iy, 0, gh);
        if count > 1 {
            let badge = format!("{} 项", count);
            let bw = self.px(if count < 10 { 40.0 } else { 50.0 });
            let bh = self.px(19.0);
            let bx1 = gw - bw - self.px(4.0);
            let by1 = iy + icon_sz - bh - self.px(2.0);
            let bx2 = gw - self.px(4.0);
            let by2 = by1 + bh;
            blend_round_rect(
                &mut content,
                gw,
                gh,
                bx1 as f32,
                by1 as f32,
                bx2 as f32,
                by2 as f32,
                (bh as f32) * 0.5,
                (0x35, 0x62, 0xD6),
                0.94,
            );
            blend_round_ring(
                &mut content,
                gw,
                gh,
                bx1 as f32,
                by1 as f32,
                bx2 as f32,
                by2 as f32,
                (bh as f32) * 0.5,
                self.px(1.0).max(1) as f32,
                (0xFF, 0xFF, 0xFF),
                0.55,
            );
            let br = RECT {
                left: bx1,
                top: by1,
                right: bx2,
                bottom: by2,
            };
            draw_text_content(
                &mut content,
                gw,
                gh,
                &badge,
                self.font_label,
                (0xFF, 0xFF, 0xFF),
                &br,
                DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
                0,
                gh,
                1.0,
            );
        }
        let lr = RECT {
            left: self.px(4.0),
            top: iy + icon_sz + self.px(2.0),
            right: gw - self.px(4.0),
            bottom: gh - self.px(2.0),
        };
        let shadow = self.px(1.0);
        let lr_sh = RECT {
            left: lr.left + shadow,
            top: lr.top + shadow,
            right: lr.right + shadow,
            bottom: lr.bottom + shadow,
        };
        draw_text_content(
            &mut content,
            gw,
            gh,
            &name,
            self.font_label,
            (0, 0, 0),
            &lr_sh,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX,
            0,
            gh,
            0.7,
        );
        draw_text_content(
            &mut content,
            gw,
            gh,
            &name,
            self.font_label,
            (0xF2, 0xF6, 0xFF),
            &lr,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX,
            0,
            gh,
            1.0,
        );
        let hwnd = self.ensure_drag_window();
        if hwnd.is_null() {
            return;
        }
        self.drag_ghost_w = gw;
        self.drag_ghost_h = gh;
        let mut cur = POINT::default();
        GetCursorPos(&mut cur);
        let (gx, gy) = self.ghost_pos_for(cur, gw, gh);
        let screen = GetDC(null_mut());
        if screen.is_null() {
            return;
        }
        let dc = CreateCompatibleDC(screen);
        ReleaseDC(null_mut(), screen);
        if dc.is_null() {
            return;
        }
        let bi = BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: gw,
            biHeight: -gh,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: 0,
            biSizeImage: 0,
            biXPelsPerMeter: 0,
            biYPelsPerMeter: 0,
            biClrUsed: 0,
            biClrImportant: 0,
        };
        let mut bits: *mut c_void = null_mut();
        let bmp = CreateDIBSection(dc, &bi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        if bmp.is_null() || bits.is_null() {
            if !bmp.is_null() {
                DeleteObject(bmp);
            }
            DeleteDC(dc);
            return;
        }
        let old = SelectObject(dc, bmp);
        std::ptr::copy_nonoverlapping(content.as_ptr(), bits as *mut u8, content.len());
        let dst = POINT { x: gx, y: gy };
        let src = POINT { x: 0, y: 0 };
        let sz = SIZE { cx: gw, cy: gh };
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER,
            BlendFlags: 0,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA,
        };
        ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        UpdateLayeredWindow(hwnd, null_mut(), &dst, &sz, dc, &src, 0, &blend, ULW_ALPHA);
        SetWindowPos(
            hwnd,
            HWND_TOPMOST,
            gx,
            gy,
            0,
            0,
            SWP_NOSIZE | SWP_NOACTIVATE,
        );
        SelectObject(dc, old);
        DeleteObject(bmp);
        DeleteDC(dc);
    }

    unsafe fn update_drag_ghost_pos(&mut self) {
        if self.drag_hwnd.is_null() || IsWindow(self.drag_hwnd) == 0 {
            return;
        }
        let (gw, gh) = (self.drag_ghost_w, self.drag_ghost_h);
        if gw <= 0 || gh <= 0 {
            return;
        }
        let mut cur = POINT::default();
        GetCursorPos(&mut cur);
        let (gx, gy) = self.ghost_pos_for(cur, gw, gh);
        SetWindowPos(
            self.drag_hwnd,
            HWND_TOPMOST,
            gx,
            gy,
            0,
            0,
            SWP_NOSIZE | SWP_NOACTIVATE,
        );
    }

    unsafe fn hide_drag_ghost(&mut self) {
        if !self.drag_hwnd.is_null() && IsWindow(self.drag_hwnd) != 0 {
            ShowWindow(self.drag_hwnd, 0);
        }
        self.drag_ghost_w = 0;
        self.drag_ghost_h = 0;
    }

    unsafe fn marquee_mouse(&mut self, msg: UINT, pt: POINT) {
        if msg == WM_LBUTTONUP {
            let Some(mq) = self.marquee.take() else {
                return;
            };
            self.hide_marquee_window();
            if mq.moved {
                if let Some(first) = self.dicon_sel.iter().next() {
                    self.dicon_sel_anchor = Some(first.clone());
                }
                crate::log(&format!("桌面整理: 桌面框选 {} 项", self.dicon_sel.len()));
            } else if !mq.add {
                self.dicon_sel_anchor = None;
                self.apply_dicon_selection(HashSet::new());
            }
            return;
        }
        if msg == WM_RBUTTONDOWN {
            if let Some(mq) = self.marquee.take() {
                self.hide_marquee_window();
                self.apply_dicon_selection(mq.base);
            }
            return;
        }
        let Some(mq) = self.marquee.as_ref() else {
            return;
        };
        let (ax, ay) = mq.anchor;
        let add = mq.add;
        let was_moved = mq.moved;
        let base = mq.base.clone();
        let dx = (pt.x - ax).abs();
        let dy = (pt.y - ay).abs();
        if !was_moved && dx < 4 && dy < 4 {
            return;
        }
        if let Some(m) = self.marquee.as_mut() {
            m.moved = true;
        }
        let (x1, y1, x2, y2) = (ax.min(pt.x), ay.min(pt.y), ax.max(pt.x), ay.max(pt.y));
        let mut sel = if add { base } else { HashSet::new() };
        for w in &self.dicon_wins {
            if w.x < x2 && w.x + w.w > x1 && w.y < y2 && w.y + w.h > y1 {
                sel.insert(w.path.to_lowercase());
            }
        }
        self.update_marquee_window(x1, y1, x2, y2);
        self.apply_dicon_selection(sel);
    }

    unsafe fn ensure_mouse_hook(&mut self) {
        if !self.mouse_hook.is_null() {
            return;
        }
        let h = SetWindowsHookExW(
            WH_MOUSE_LL,
            Some(marquee_mouse_hook),
            GetModuleHandleW(null()),
            0,
        );
        if h.is_null() {
            crate::log(&format!("桌面图标框选钩子安装失败 err={}", GetLastError()));
        } else {
            self.mouse_hook = h;
        }
    }

    unsafe fn render_dicon(&self, win: &DIconWin) {
        if win.hwnd.is_null() || win.w <= 0 || win.h <= 0 {
            return;
        }
        let (cw, ch) = (win.w, win.h);
        let mut content = vec![0u8; (cw * ch * 4) as usize];
        let selected = self.dicon_sel.contains(&win.path.to_lowercase());
        if selected || win.hover {
            let (rgb, alpha) = if selected {
                ((0x9Bu8, 0xBAu8, 0xFFu8), 0.30f32)
            } else {
                ((0xFFu8, 0xFFu8, 0xFFu8), 0.17f32)
            };
            blend_round_rect(
                &mut content,
                cw,
                ch,
                self.px(2.0) as f32,
                self.px(1.0) as f32,
                (cw - self.px(2.0)) as f32,
                (ch - self.px(1.0)) as f32,
                self.px(10.0) as f32,
                rgb,
                alpha,
            );
        }
        if win.icon_sz > 0 {
            let dx = (cw - win.icon_sz) / 2;
            let dy = self.px(2.0);
            blend_icon_content(&mut content, cw, ch, &win.icon, win.icon_sz, dx, dy, 0, ch);
        }
        let top = if win.icon_sz > 0 { self.px(2.0) + win.icon_sz + self.px(2.0) } else { self.px(4.0) };
        let left = self.px(1.0);
        let right = cw - self.px(1.0);
        let bottom = ch - self.px(1.0);
        let flags = DT_CENTER | DT_WORDBREAK | DT_NOPREFIX;
        let editing = self
            .edit
            .as_ref()
            .map(|e| match &e.target {
                EditTarget::DIcon(p) => *p == win.path,
                _ => false,
            })
            .unwrap_or(false);
        if !editing {
            let shadow = RECT { left: left + 1, top: top + 1, right: right + 1, bottom: bottom + 1 };
            draw_text_content(&mut content, cw, ch, &win.name, self.dicon_font, (0, 0, 0), &shadow, flags, 0, ch, 0.62);
            let rect = RECT { left, top, right, bottom };
            draw_text_content(&mut content, cw, ch, &win.name, self.dicon_font, (242, 246, 255), &rect, flags, 0, ch, 1.0);
        }
        unsafe {
            DICON_SCRATCH.with(|cell| {
                let mut opt = cell.borrow_mut();
                let need_new = match opt.as_ref() {
                    Some(sc) => sc.w != cw || sc.h != ch,
                    None => true,
                };
                if need_new {
                    if let Some(sc) = opt.take() {
                        SelectObject(sc.dc, sc.old);
                        DeleteObject(sc.bmp);
                        DeleteDC(sc.dc);
                    }
                    let screen = GetDC(null_mut());
                    if screen.is_null() {
                        return;
                    }
                    let dc = CreateCompatibleDC(screen);
                    ReleaseDC(null_mut(), screen);
                    if dc.is_null() {
                        return;
                    }
                    let bi = BITMAPINFOHEADER {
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
                    let mut bits: *mut c_void = null_mut();
                    let bmp = CreateDIBSection(dc, &bi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
                    if bmp.is_null() || bits.is_null() {
                        if !bmp.is_null() {
                            DeleteObject(bmp);
                        }
                        DeleteDC(dc);
                        return;
                    }
                    let old = SelectObject(dc, bmp);
                    *opt = Some(DiconScratch {
                        dc,
                        bmp,
                        old,
                        bits: bits as *mut u8,
                        w: cw,
                        h: ch,
                    });
                }
                let sc = match opt.as_ref() {
                    Some(s) => s,
                    None => return,
                };
                std::ptr::copy_nonoverlapping(content.as_ptr(), sc.bits, content.len());
                let dst = POINT { x: win.x, y: win.y };
                let src = POINT { x: 0, y: 0 };
                let sz = SIZE { cx: cw, cy: ch };
                let blend = BLENDFUNCTION {
                    BlendOp: AC_SRC_OVER,
                    BlendFlags: 0,
                    SourceConstantAlpha: 255,
                    AlphaFormat: AC_SRC_ALPHA,
                };
                UpdateLayeredWindow(win.hwnd, null_mut(), &dst, &sz, sc.dc, &src, 0, &blend, ULW_ALPHA);
            });
        }
    }

    unsafe fn refresh_dicons(&mut self) {
        if self.dicon_wins.iter().any(|d| d.drag) {
            return;
        }
        if self.mouse_hook.is_null() && self.enabled && !self.hide_icons {
            self.ensure_mouse_hook();
        }
        self.load_dicon_manual();
        if !self.enabled || self.hide_icons {
            self.destroy_dicon_wins();
            self.dicon_sig = 0;
            self.marquee = None;
            self.hide_marquee_window();
            self.dicon_sel.clear();
            self.dicon_sel_anchor = None;
            return;
        }
        let order = self.compute_dicon_order(&self.dicon_manual);
        if !self.dicon_sel.is_empty() || self.dicon_sel_anchor.is_some() {
            let alive: HashSet<String> = order.iter().map(|(p, _, _)| p.to_lowercase()).collect();
            self.dicon_sel.retain(|p| alive.contains(p));
            if let Some(a) = self.dicon_sel_anchor.clone() {
                if !alive.contains(&a) {
                    self.dicon_sel_anchor = None;
                }
            }
        }
        let cell_w = self.px(DICON_W_DIP).max(40);
        let cell_h = self.px(DICON_H_DIP).max(40);
        let mut sig: u64 = 0xcbf29ce484222325;
        for (path, x, y) in order.iter() {
            for b in path.to_lowercase().bytes().chain(x.to_le_bytes()).chain(y.to_le_bytes()) {
                sig ^= b as u64;
                sig = sig.wrapping_mul(0x100000001b3);
            }
            sig ^= 0xff;
            sig = sig.wrapping_mul(0x100000001b3);
        }
        sig ^= cell_w as u64;
        sig = sig.wrapping_mul(0x100000001b3);
        sig ^= cell_h as u64;
        let same = sig == self.dicon_sig
            && self.dicon_wins.len() == order.len()
            && self.dicon_wins.iter().all(|w| !w.hwnd.is_null() && IsWindow(w.hwnd) != 0);
        if same {
            return;
        }
        let owner = find_desktop_host();
        let icon_sz = self.px(DICON_ICON_DIP).max(24);
        let cls = wide(DICON_CLASS);
        // 增量复用已有桌面图标窗口：只销毁消失的、创建新增的，避免每次变化全量重建与重复取图标
        let mut old: Vec<DIconWin> = std::mem::take(&mut self.dicon_wins);
        // 预取需要新建窗口的图标（并行，避免开机时几十个 Shell 图标调用串行阻塞）
        let reusable: HashSet<String> = old
            .iter()
            .filter(|w| {
                !w.hwnd.is_null() && IsWindow(w.hwnd) != 0 && w.w == cell_w && w.h == cell_h && w.icon_sz == icon_sz
            })
            .map(|w| w.path.to_lowercase())
            .collect();
        let mut need_paths: Vec<String> = Vec::new();
        let mut seen_need: HashSet<String> = HashSet::new();
        for (path, _, _) in order.iter() {
            if is_recycle_path(path) {
                continue;
            }
            let low = path.to_lowercase();
            if reusable.contains(&low) || seen_need.contains(&low) {
                continue;
            }
            if Path::new(path).exists() {
                seen_need.insert(low);
                need_paths.push(path.clone());
            }
        }
        let mut preloaded = load_icons_parallel(&need_paths, icon_sz);
        for (path, x, y) in order {
            if let Some(pos) = old.iter().position(|w| w.path.eq_ignore_ascii_case(&path)) {
                let mut w = old.remove(pos);
                let alive = !w.hwnd.is_null() && IsWindow(w.hwnd) != 0;
                if alive && w.w == cell_w && w.h == cell_h && w.icon_sz == icon_sz {
                    if w.x != x || w.y != y {
                        w.x = x;
                        w.y = y;
                        SetWindowPos(
                            w.hwnd,
                            null_mut(),
                            x,
                            y,
                            0,
                            0,
                            SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
                        );
                    }
                    self.dicon_wins.push(w);
                    continue;
                }
                if alive {
                    DestroyWindow(w.hwnd);
                }
            }
            let (name, icon) = if is_recycle_path(&path) {
                load_recycle_icon(icon_sz)
            } else {
                if !Path::new(&path).exists() {
                    continue;
                }
                preloaded
                    .remove(&path.to_lowercase())
                    .unwrap_or_else(|| load_item_icon(&path, icon_sz))
            };
            let name = fit_dicon_label(self.dicon_font, &name, cell_w - self.px(2.0));
            let wname = wide(&name);
            let hwnd = CreateWindowExW(
                WS_EX_LAYERED | WS_EX_TOOLWINDOW,
                cls.as_ptr(),
                wname.as_ptr(),
                WS_POPUP,
                x,
                y,
                cell_w,
                cell_h,
                null_mut(),
                null_mut(),
                self.hinst,
                null_mut(),
            );
            if hwnd.is_null() {
                continue;
            }
            if !owner.is_null() {
                SetWindowLongPtrW(hwnd, GWLP_HWNDPARENT, owner as isize);
            }
            crate::disable_dwm_frame(hwnd);
            let win = DIconWin {
                hwnd,
                path,
                name,
                icon,
                icon_sz,
                x,
                y,
                w: cell_w,
                h: cell_h,
                drag: false,
                moved: false,
                hover: false,
                drag_off: (0, 0),
                drag_from: (x, y),
                drag_cell: (0, 0),
            };
            self.render_dicon(&win);
            ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            SetWindowPos(hwnd, HWND_BOTTOM, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
            self.dicon_wins.push(win);
        }
        for w in old {
            if !w.hwnd.is_null() && IsWindow(w.hwnd) != 0 {
                DestroyWindow(w.hwnd);
            }
        }
        self.dicon_sig = sig;
    }

    unsafe fn show_dicon_menu(&mut self, idx: usize) {
        let Some(win) = self.dicon_wins.get(idx) else { return };
        let hwnd = win.hwnd;
        let path = win.path.clone();
        let low = path.to_lowercase();
        let multi_count = if self.dicon_sel.len() > 1 && self.dicon_sel.contains(&low) {
            self.dicon_sel.len()
        } else {
            let single = self.dicon_sel.len() == 1 && self.dicon_sel.contains(&low);
            if !single {
                let mut s = HashSet::new();
                s.insert(low.clone());
                self.dicon_sel_anchor = Some(low.clone());
                self.apply_dicon_selection(s);
            }
            0
        };
        let has_custom = self.dicon_manual.contains_key(&low);
        let mut extras_owned: Vec<(usize, String)> = vec![(0x9004, "重命名".to_string())];
        if is_pinnable_path(&path) {
            extras_owned.push((PIN_EXTRA_ID, "固定到任务栏".to_string()));
        }
        if has_custom {
            extras_owned.push((0x9001, "恢复自动整理位置".to_string()));
        }
        if multi_count > 1 {
            extras_owned.push((
                DICON_DEL_SELECTED,
                format!("删除到回收站（{} 项）", multi_count),
            ));
        }
        let extras: Vec<(usize, &str)> = extras_owned
            .iter()
            .map(|(id, s)| (*id, s.as_str()))
            .collect();
        let sel = show_native_shell_menu(
            hwnd,
            &path,
            is_recycle_path(&path),
            &extras,
            multi_count > 1,
        );
        match sel {
            0x9004 => {
                if let Some(w) = self.dicon_wins.get(idx).map(|w| w.hwnd) {
                    if !w.is_null() {
                        SetTimer(w, RENAME_TIMER_BOX, 80, null());
                    }
                }
            }
            0x9001 => {
                self.restore_dicon_default_pos(&low);
            }
            DICON_DEL_SELECTED => {
                self.delete_selected_dicons_recycle();
            }
            PIN_EXTRA_ID => pin_to_taskbar_async(path.clone()),
            _ => {}
        }
    }

    unsafe fn delete_selected_dicons_recycle(&mut self) {
        let sel: HashSet<String> = self.dicon_sel.iter().cloned().collect();
        let targets: Vec<(String, String)> = self
            .dicon_wins
            .iter()
            .filter(|w| sel.contains(&w.path.to_lowercase()) && !is_recycle_path(&w.path))
            .map(|w| (w.path.clone(), w.name.clone()))
            .collect();
        if targets.is_empty() {
            return;
        }
        let mut from: Vec<u16> = Vec::new();
        for (path, _) in &targets {
            from.extend(path.encode_utf16());
            from.push(0);
        }
        from.push(0);
        let mut fop: SHFILEOPSTRUCTW = zeroed();
        fop.hwnd = self.dicon_wins.first().map(|w| w.hwnd).unwrap_or(null_mut());
        fop.wFunc = FO_DELETE;
        fop.pFrom = from.as_ptr();
        fop.fFlags = FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_SILENT | FOF_NOERRORUI;
        let r = SHFileOperationW(&mut fop);
        let deleted: HashSet<String> = targets
            .iter()
            .filter(|(p, _)| !Path::new(p).exists())
            .map(|(p, _)| p.to_lowercase())
            .collect();
        if !deleted.is_empty() {
            for low in &deleted {
                self.dicon_manual.remove(low);
            }
            self.persist_dicon_manual();
            self.dicon_sel.retain(|p| !deleted.contains(p));
            if let Some(a) = self.dicon_sel_anchor.clone() {
                if deleted.contains(&a) {
                    self.dicon_sel_anchor = self.dicon_sel.iter().next().cloned();
                }
            }
            self.dicon_sig = 0;
            self.refresh_dicons();
            crate::log(&format!(
                "桌面整理: 删除到回收站 {} 项，r={}",
                deleted.len(),
                r
            ));
        } else if r != 0 {
            crate::log(&format!("桌面整理: 删除到回收站失败 r={}", r));
        }
    }

    unsafe fn set_appearance(&mut self, key: &str, val: &str) {
        crate::write_cfg_values(&[(key, val)]);
        self.load_settings();
        for i in 0..self.boxes.len() {
            self.render_box(i);
        }
    }

    unsafe fn load_settings(&mut self) {
        self.panel_opacity = crate::read_cfg_value("DESKORG_OPACITY")
            .and_then(|v| v.parse::<f32>().ok())
            .unwrap_or(58.0)
            .clamp(20.0, 100.0)
            / 100.0;
        self.panel_refract = crate::read_cfg_value("DESKORG_REFRACT")
            .and_then(|v| v.parse::<f32>().ok())
            .unwrap_or(100.0)
            .clamp(20.0, 180.0)
            / 100.0;
        self.box_radius_dip = crate::read_cfg_value("DESKORG_RADIUS")
            .and_then(|v| v.parse::<f64>().ok())
            .unwrap_or(8.0)
            .clamp(0.0, 24.0);
        self.text_shadow = crate::read_cfg_flag("DESKORG_TEXT_SHADOW", true);
        self.auto_tidy_minutes = crate::read_cfg_value("DESKORG_AUTO_TIDY")
            .and_then(|v| v.parse::<u32>().ok())
            .unwrap_or(0);
        self.hotkey_on = crate::read_cfg_flag("DESKORG_HOTKEY", true);
    }

    unsafe fn open_stats_file() -> PathBuf {
        boxes_file().with_file_name("玻璃小组件.openstats")
    }

    unsafe fn load_open_stats(&mut self) {
        if let Ok(text) = std::fs::read_to_string(Self::open_stats_file()) {
            for line in text.lines() {
                let mut parts = line.trim().split('|');
                let Some(p) = parts.next().and_then(decode_b64) else { continue };
                let cnt = parts.next().and_then(|v| v.parse::<u32>().ok()).unwrap_or(0);
                let ts = parts.next().and_then(|v| v.parse::<u64>().ok()).unwrap_or(0);
                self.open_stats.insert(p.to_lowercase(), (cnt, ts));
            }
        }
    }

    unsafe fn persist_open_stats(&self) {
        let mut text = String::new();
        for (p, (cnt, ts)) in &self.open_stats {
            text.push_str(&encode_b64(p));
            text.push('|');
            text.push_str(&cnt.to_string());
            text.push('|');
            text.push_str(&ts.to_string());
            text.push('\n');
        }
        let _ = std::fs::write(Self::open_stats_file(), text);
    }

    fn note_opened(&mut self, path: &str) {
        let low = path.to_lowercase();
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let e = self.open_stats.entry(low).or_insert((0, 0));
        e.0 = e.0.saturating_add(1);
        e.1 = now;
        unsafe {
            self.persist_open_stats();
        }
    }

    /// 把各格子夹回所在显示器工作区（换分辨率/DPI/异机配置时防止格子跑出屏幕）
    unsafe fn clamp_boxes_to_work_area(&mut self) -> bool {
        let mut changed = false;
        for i in 0..self.boxes.len() {
            let (x, y, w, h) = {
                let b = &self.boxes[i];
                (b.x, b.y, b.w, b.h)
            };
            let (_, work) = crate::monitor_rect_from_point(x + w / 2, y + h / 2);
            let max_w = (work.right - work.left).max(self.px(MIN_W_DIP));
            let max_h = (work.bottom - work.top).max(self.px(MIN_H_DIP));
            let nw = w.min(max_w);
            let nh = h.min(max_h);
            let nx = x.clamp(work.left, (work.right - nw).max(work.left));
            let ny = y.clamp(work.top, (work.bottom - nh).max(work.top));
            if w != nw || h != nh || x != nx || y != ny {
                let b = &mut self.boxes[i];
                b.x = nx;
                b.y = ny;
                b.w = nw;
                b.h = nh;
                changed = true;
            }
        }
        changed
    }

    unsafe fn on_display_changed(&mut self) {
        for i in 0..self.boxes.len() {
            let (x, y, w, h) = {
                let b = &self.boxes[i];
                (b.x, b.y, b.w, b.h)
            };
            let (_, work) = crate::monitor_rect_from_point(x + w / 2, y + h / 2);
            let max_w = (work.right - work.left).max(self.px(MIN_W_DIP));
            let max_h = (work.bottom - work.top).max(self.px(MIN_H_DIP));
            let nw = w.min(max_w);
            let nh = h.min(max_h);
            let nx = x.clamp(work.left, (work.right - nw).max(work.left));
            let ny = y.clamp(work.top, (work.bottom - nh).max(work.top));
            if w != nw || h != nh || x != nx || y != ny {
                let b = &mut self.boxes[i];
                b.x = nx;
                b.y = ny;
                b.w = nw;
                b.h = nh;
                if !b.hwnd.is_null() && IsWindow(b.hwnd) != 0 {
                    SetWindowPos(b.hwnd, null_mut(), nx, ny, nw, nh, SWP_NOZORDER | SWP_NOACTIVATE);
                }
                self.render_box(i);
            }
        }
        self.persist();
    }

    unsafe fn toggle_boxes_hidden(&mut self) {
        if !self.enabled {
            return;
        }
        self.boxes_hidden = !self.boxes_hidden;
        let show = !self.boxes_hidden;
        for i in 0..self.boxes.len() {
            let hwnd = self.boxes[i].hwnd;
            if !hwnd.is_null() && IsWindow(hwnd) != 0 {
                ShowWindow(hwnd, if show { SW_SHOWNOACTIVATE } else { 0 });
                if show {
                    self.render_box(i);
                }
            }
        }
    }

    unsafe fn desktop_roots_lower() -> Vec<String> {
        desktop_dirs()
            .into_iter()
            .map(|d| d.to_string_lossy().trim_end_matches(['\\', '/']).to_lowercase())
            .collect()
    }

    unsafe fn hidden_file_path() -> PathBuf {
        boxes_file().with_file_name("玻璃小组件.hidden")
    }

    unsafe fn load_hidden_state(&mut self) {
        if let Ok(text) = std::fs::read_to_string(Self::hidden_file_path()) {
            for line in text.lines() {
                let p = line.trim();
                if !p.is_empty() {
                    self.hidden_paths.insert(p.to_lowercase());
                }
            }
        }
    }

    unsafe fn persist_hidden_state(&self) {
        let mut text = String::new();
        for p in &self.hidden_paths {
            text.push_str(p);
            text.push('\n');
        }
        let _ = std::fs::write(Self::hidden_file_path(), text);
    }

    unsafe fn unboxed_file() -> PathBuf {
        boxes_file().with_file_name("玻璃小组件.unboxed")
    }

    unsafe fn load_unboxed(&mut self) {
        if let Ok(text) = std::fs::read_to_string(Self::unboxed_file()) {
            for line in text.lines() {
                let p = line.trim();
                if !p.is_empty() {
                    self.unboxed.insert(p.to_lowercase());
                }
            }
        }
    }

    unsafe fn persist_unboxed(&self) {
        let mut text = String::new();
        for p in &self.unboxed {
            text.push_str(p);
            text.push('\n');
        }
        let _ = std::fs::write(Self::unboxed_file(), text);
    }

    fn hidden_sig(&self) -> u64 {
        let mut h: u64 = 0xcbf29ce484222325;
        for b in &self.boxes {
            for it in &b.items {
                for byte in it.path.to_lowercase().bytes() {
                    h ^= byte as u64;
                    h = h.wrapping_mul(0x100000001b3);
                }
                h ^= 0xff;
                h = h.wrapping_mul(0x100000001b3);
            }
        }
        h
    }

    unsafe fn rebuild_watches(&mut self) {
        for h in self.watch_handles.drain(..) {
            FindCloseChangeNotification(h);
        }
        let mut dirs: Vec<PathBuf> = desktop_dirs();
        for b in &self.boxes {
            if b.kind == 6 && !b.map_root.is_empty() {
                let p = PathBuf::from(&b.map_root);
                if p.is_dir() {
                    dirs.push(p);
                }
            }
        }
        let filter = FILE_NOTIFY_CHANGE_FILE_NAME
            | FILE_NOTIFY_CHANGE_DIR_NAME
            | FILE_NOTIFY_CHANGE_LAST_WRITE
            | FILE_NOTIFY_CHANGE_SIZE
            | FILE_NOTIFY_CHANGE_ATTRIBUTES;
        for d in dirs {
            let w = wide(&d.to_string_lossy());
            let h = FindFirstChangeNotificationW(w.as_ptr(), 0, filter);
            if !h.is_null() && h != INVALID_HANDLE_VALUE {
                self.watch_handles.push(h);
            }
        }
    }

    /// 自动分类格子（1 文件夹 / 2 文档 / 3 图片 / 4 其他）：从桌面实时同步对应类型项目
    unsafe fn sync_auto_boxes(&mut self) {
        self.sync_auto_boxes_notify(false);
    }

    unsafe fn sync_auto_boxes_notify(&mut self, notify: bool) {
        let all = collect_desktop_paths();
        let mut dirty: Vec<usize> = Vec::new();
        let mut notices: Vec<(usize, Vec<String>)> = Vec::new();
        for i in 0..self.boxes.len() {
            let kind = self.boxes[i].kind;
            if kind == 0 || kind == 6 || self.boxes[i].browse.is_some() {
                continue;
            }
            self.boxes[i]
                .extra_items
                .retain(|p| Path::new(p).exists());
            let old_lows: HashSet<String> = self.boxes[i]
                .items
                .iter()
                .map(|it| it.path.to_lowercase())
                .collect();
            let mut want: Vec<String> = if kind == 5 {
                let cat = match self.boxes[i].group {
                    0 => 2u8,
                    1 => 7u8,
                    _ => 4u8,
                };
                all.iter()
                    .filter(|p| classify_desktop_path(p) == cat)
                    .cloned()
                    .collect()
            } else {
                all.iter()
                    .filter(|p| classify_desktop_path(p) == kind)
                    .cloned()
                    .collect()
            };
            want.retain(|p| !self.unboxed.contains(&p.to_lowercase()));
            let extras = self.boxes[i].extra_items.clone();
            for p in extras {
                let low = p.to_lowercase();
                if !want.iter().any(|x| x.to_lowercase() == low) {
                    want.push(p);
                }
            }
            if self.sync_box_items_from(i, &want) {
                self.reorder_box(i);
                self.render_box(i);
                dirty.push(i);
                if notify {
                    let new_paths: Vec<String> = self.boxes[i]
                        .items
                        .iter()
                        .filter(|it| !old_lows.contains(&it.path.to_lowercase()))
                        .map(|it| it.path.clone())
                        .collect();
                    if !new_paths.is_empty() {
                        notices.push((i, new_paths));
                    }
                }
            }
        }
        if !dirty.is_empty() {
            self.persist();
        }
        for (bi, new_paths) in notices {
            self.start_auto_notice(bi, &new_paths);
        }
    }

    /// 自动收集到新项目后：选中新项目、滚动到其位置，并让格子高光闪两下
    unsafe fn start_auto_notice(&mut self, idx: usize, new_paths: &[String]) {
        if idx >= self.boxes.len() {
            return;
        }
        let prefer = new_paths
            .iter()
            .rev()
            .find(|p| self.pending_new.contains(&p.to_lowercase()))
            .or_else(|| new_paths.last());
        let Some(low) = prefer.and_then(|p| {
            let low = p.to_lowercase();
            if self.boxes[idx]
                .items
                .iter()
                .any(|it| it.path.to_lowercase() == low)
            {
                Some(low)
            } else {
                None
            }
        }) else {
            return;
        };
        let Some(ii) = self.boxes[idx]
            .items
            .iter()
            .position(|it| it.path.to_lowercase() == low)
        else {
            return;
        };
        let now = GetTickCount64();
        let name = self.boxes[idx].items[ii].name.clone();
        let title = self.boxes[idx].title.clone();
        self.boxes[idx].multi_sel = vec![low];
        self.boxes[idx].sel_anchor = Some(ii);
        self.boxes[idx].sel_flash_until = now + SEL_FLASH_MS;
        self.boxes[idx].notice_start = now;
        self.boxes[idx].hover = None;
        self.scroll_box_to_item(idx, ii);
        self.render_box(idx);
        crate::log(&format!(
            "桌面整理: 自动收纳 {} 项到「{}」（{}）",
            new_paths.len(),
            title,
            name
        ));
    }

    /// 滚动格子使第 ii 项完整可见（键盘定位与自动收纳共用）
    unsafe fn scroll_box_to_item(&mut self, idx: usize, ii: usize) {
        if idx >= self.boxes.len() {
            return;
        }
        let (title_h, _, _, cell_h, _, cols, max_scroll) = {
            let b = &self.boxes[idx];
            self.layout_metrics(b.w, b.h, &b.items, b.icon_size, b.kind)
        };
        if max_scroll <= 0 {
            return;
        }
        let cols = cols.max(1) as usize;
        let tab_h = self.tab_bar_h(self.boxes[idx].kind);
        let view_top = title_h + tab_h + self.px(4.0);
        let view_bottom = self.boxes[idx].h - self.px(10.0);
        let row = (ii / cols) as i32;
        let old_scroll = self.boxes[idx].scroll;
        let cell_y = view_top + row * cell_h - old_scroll;
        let mut scroll = old_scroll;
        if cell_y < view_top {
            scroll = (old_scroll - (view_top - cell_y)).max(0);
        } else if cell_y + cell_h > view_bottom {
            scroll = (old_scroll + (cell_y + cell_h - view_bottom)).min(max_scroll);
        }
        self.boxes[idx].scroll = scroll;
        if scroll != old_scroll {
            self.boxes[idx].scroll_show_until = GetTickCount64() + 1800;
        }
    }

    /// 映射目录格子（kind==6）：同步目录内容（当前子目录或根目录）
    unsafe fn sync_mapped_box(&mut self, idx: usize) -> bool {
        if idx >= self.boxes.len() {
            return false;
        }
        let root = self.boxes[idx].map_root.clone();
        if root.is_empty() {
            return false;
        }
        let dir = if self.boxes[idx].map_sub.is_empty() {
            root
        } else {
            self.boxes[idx].map_sub.clone()
        };
        let mut paths: Vec<String> = collect_dir_item_paths(&dir);
        // 已被手动放进其它格子的项目不再在映射格重复显示
        let in_other_box: HashSet<String> = self
            .boxes
            .iter()
            .enumerate()
            .filter(|(bi, b)| *bi != idx && b.kind != 6)
            .flat_map(|(_, b)| b.items.iter().map(|it| it.path.to_lowercase()))
            .collect();
        if !in_other_box.is_empty() {
            paths.retain(|p| !in_other_box.contains(&p.to_lowercase()));
        }
        paths.sort_by_key(|p| p.to_lowercase());
        let changed = self.sync_box_items_from(idx, &paths);
        if changed {
            self.reorder_box(idx);
            self.render_box(idx);
            self.persist();
        }
        changed
    }

    unsafe fn choose_map_folder(&mut self, idx: usize) {
        if idx >= self.boxes.len() {
            return;
        }
        if self.boxes[idx].browse.is_some() {
            self.exit_box_browse(idx);
        }
        let hwnd = self.boxes[idx].hwnd;
        if let Some(dir) = pick_folder_dialog(hwnd, None) {
            self.boxes[idx].kind = 6;
            self.boxes[idx].map_root = dir;
            self.boxes[idx].map_sub.clear();
            self.rebuild_watches();
            self.sync_mapped_box(idx);
            self.reorder_box(idx);
            self.persist();
            self.render_box(idx);
        }
    }

    /// 映射目录格子进入子目录后、或普通格格内浏览文件夹时，标题栏左侧「‹ 返回」按钮的矩形
    fn map_back_rect(&self, idx: usize) -> Option<(i32, i32, i32, i32)> {
        let b = self.boxes.get(idx)?;
        let show = if b.kind == 6 {
            !b.map_sub.is_empty()
        } else {
            b.browse.is_some()
        };
        if !show {
            return None;
        }
        let pad = self.px(PAD_DIP);
        let title_h = self.px(TITLE_H_DIP);
        let top = self.px(6.0);
        let bottom = (title_h - self.px(6.0)).max(top + self.px(18.0));
        Some((pad, top, pad + self.px(58.0), bottom))
    }

    /// 普通格进入文件夹（格内浏览）：保存原内容并在该格内显示文件夹内容，点击「‹ 返回」恢复
    unsafe fn enter_box_folder(&mut self, idx: usize, dir: &str) {
        if idx >= self.boxes.len() || !Path::new(dir).is_dir() {
            return;
        }
        if self.boxes[idx].browse.is_some() {
            if let Some(br) = self.boxes[idx].browse.as_mut() {
                br.cur = dir.to_string();
            }
        } else {
            let saved_items = std::mem::take(&mut self.boxes[idx].items);
            let saved_scroll = self.boxes[idx].scroll;
            let saved_group = self.boxes[idx].group;
            let saved_multi_sel = std::mem::take(&mut self.boxes[idx].multi_sel);
            let saved_sel_anchor = self.boxes[idx].sel_anchor.take();
            let saved_hover = self.boxes[idx].hover.take();
            self.boxes[idx].browse = Some(BoxBrowse {
                root: dir.to_string(),
                cur: dir.to_string(),
                saved_items,
                saved_scroll,
                saved_group,
                saved_multi_sel,
                saved_sel_anchor,
                saved_hover,
            });
        }
        let paths = self.browse_dir_paths(idx, dir);
        self.boxes[idx].multi_sel.clear();
        self.boxes[idx].sel_anchor = None;
        self.boxes[idx].hover = None;
        self.boxes[idx].scroll = 0;
        self.boxes[idx].sel_flash_until = 0;
        self.sync_box_items_from(idx, &paths);
        self.reorder_box(idx);
        self.render_box(idx);
        crate::log(&format!("桌面整理: 打开文件夹 {}", dir));
    }

    /// 浏览文件夹时读取目录项（跳过隐藏/系统/垃圾项及已在其它格子里的项目）
    unsafe fn browse_dir_paths(&self, idx: usize, dir: &str) -> Vec<String> {
        let mut paths = collect_dir_item_paths(dir);
        let in_other_box: HashSet<String> = self
            .boxes
            .iter()
            .enumerate()
            .filter(|(bi, b)| *bi != idx && b.kind != 6)
            .flat_map(|(_, b)| b.items.iter().map(|it| it.path.to_lowercase()))
            .collect();
        if !in_other_box.is_empty() {
            paths.retain(|p| !in_other_box.contains(&p.to_lowercase()));
        }
        paths
    }

    /// 浏览文件夹时返回上一级；已在根目录则退出浏览、恢复格子原内容
    unsafe fn browse_go_up(&mut self, idx: usize) {
        let Some((root, cur)) = self
            .boxes
            .get(idx)
            .and_then(|b| b.browse.as_ref().map(|br| (br.root.clone(), br.cur.clone())))
        else {
            return;
        };
        let root_low = root.to_lowercase();
        let cur_low = cur.to_lowercase();
        if cur_low != root_low {
            let parent = Path::new(&cur)
                .parent()
                .map(|p| p.to_string_lossy().to_string())
                .unwrap_or_default();
            let parent_low = parent.to_lowercase();
            let inside_root = parent_low == root_low
                || parent_low.starts_with(&format!("{}\\", root_low))
                || parent_low.starts_with(&format!("{}/", root_low));
            if !parent.is_empty() && inside_root {
                if let Some(br) = self.boxes[idx].browse.as_mut() {
                    br.cur = parent.clone();
                }
                let paths = self.browse_dir_paths(idx, &parent);
                self.boxes[idx].multi_sel.clear();
                self.boxes[idx].sel_anchor = None;
                self.boxes[idx].hover = None;
                self.boxes[idx].scroll = 0;
                self.boxes[idx].sel_flash_until = 0;
                self.sync_box_items_from(idx, &paths);
                self.reorder_box(idx);
                self.render_box(idx);
                return;
            }
        }
        self.exit_box_browse(idx);
    }

    unsafe fn exit_box_browse(&mut self, idx: usize) {
        let Some(br) = self.boxes.get_mut(idx).and_then(|b| b.browse.take()) else {
            return;
        };
        let b = &mut self.boxes[idx];
        b.items = br.saved_items;
        b.scroll = br.saved_scroll;
        b.group = br.saved_group;
        b.multi_sel = br.saved_multi_sel;
        b.sel_anchor = br.saved_sel_anchor;
        b.hover = br.saved_hover;
        b.scroll_show_until = 0;
        b.sel_flash_until = 0;
        b.drop_target = None;
        b.drop_box_hover = false;
        self.render_box(idx);
    }

    unsafe fn map_go_up(&mut self, idx: usize) {
        if idx >= self.boxes.len() {
            return;
        }
        if self.boxes[idx].kind != 6 && self.boxes[idx].browse.is_some() {
            self.browse_go_up(idx);
            return;
        }
        if self.boxes[idx].map_sub.is_empty() {
            return;
        }
        let root = self.boxes[idx].map_root.clone();
        let cur = PathBuf::from(self.boxes[idx].map_sub.clone());
        let parent = cur
            .parent()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_default();
        let parent_low = parent.to_lowercase();
        let root_low = root.to_lowercase();
        self.boxes[idx].map_sub =
            if parent.is_empty() || parent_low == root_low || !parent_low.starts_with(&root_low) {
                String::new()
            } else {
                parent
            };
        self.sync_mapped_box(idx);
        self.reorder_box(idx);
        self.render_box(idx);
    }

    unsafe fn remove_item(&mut self, box_idx: usize, item_idx: usize) {
        if box_idx >= self.boxes.len() || item_idx >= self.boxes[box_idx].items.len() {
            return;
        }
        let removed = self.boxes[box_idx].items.remove(item_idx);
        self.boxes[box_idx].hover = None;
        let removed_low = removed.path.to_lowercase();
        self.boxes[box_idx].multi_sel.retain(|p| *p != removed_low);
        self.boxes[box_idx]
            .extra_items
            .retain(|p| p.to_lowercase() != removed_low);
        self.boxes[box_idx]
            .pin_paths
            .retain(|p| p.to_lowercase() != removed_low);
        // 自动收集格不记录排除项的话，15s 后会再次被收进来
        if self.boxes[box_idx].kind != 0 && self.boxes[box_idx].kind != 6 {
            self.unboxed.insert(removed_low);
            self.persist_unboxed();
        }
        self.persist();
        self.render_box(box_idx);
    }

    /// 批量从格子移除选中项（右键菜单多选操作）
    unsafe fn remove_selected_items(&mut self, idx: usize) {
        if idx >= self.boxes.len() || self.boxes[idx].kind == 6 {
            return;
        }
        let sel: HashSet<String> = self.boxes[idx].multi_sel.iter().cloned().collect();
        if sel.is_empty() {
            return;
        }
        let before = self.boxes[idx].items.len();
        let mut removed: Vec<String> = Vec::new();
        self.boxes[idx].items.retain(|it| {
            let low = it.path.to_lowercase();
            if sel.contains(&low) {
                removed.push(low);
                false
            } else {
                true
            }
        });
        if removed.is_empty() {
            return;
        }
        let removed_n = removed.len();
        self.boxes[idx]
            .extra_items
            .retain(|p| !removed.contains(&p.to_lowercase()));
        self.boxes[idx]
            .pin_paths
            .retain(|p| !removed.contains(&p.to_lowercase()));
        // 自动收集格不记录排除项的话，同步时会再被收进来
        if self.boxes[idx].kind != 0 {
            for low in removed {
                self.unboxed.insert(low);
            }
            self.persist_unboxed();
        }
        self.boxes[idx].hover = None;
        self.boxes[idx].multi_sel.clear();
        self.boxes[idx].sel_anchor = None;
        self.boxes[idx].sel_flash_until = 0;
        self.reorder_box(idx);
        self.persist();
        self.render_box(idx);
        crate::log(&format!(
            "桌面整理: 从格子批量移除 {} 项（原 {} 项）",
            removed_n, before
        ));
    }

    unsafe fn refresh_box(&mut self, idx: usize) {
        if idx >= self.boxes.len() {
            return;
        }
        let icon_sz = self.px(icon_dip_for_size(self.boxes[idx].icon_size));
        for it in self.boxes[idx].items.iter_mut() {
            let (name, icon) = load_item_icon(&it.path, icon_sz);
            it.name = name;
            it.icon = icon;
            it.disp_name.clear();
            it.disp_w = 0;
        }
        self.render_box(idx);
    }

    /// 把置顶项排到最前，其余按当前排序方式（0 手动 / 1 名称 / 2 类型 / 3 修改时间 / 4 打开次数 / 5 最近点击）排好
    fn reorder_box(&mut self, idx: usize) {
        if idx >= self.boxes.len() {
            return;
        }
        let mode = self.boxes[idx].sort_mode;
        let desc = self.boxes[idx].sort_desc;
        let stats = &self.open_stats;
        let b = &mut self.boxes[idx];
        let mut pinned: Vec<BoxItem> = Vec::new();
        let mut rest: Vec<BoxItem> = Vec::new();
        for it in b.items.drain(..) {
            if it.pinned {
                pinned.push(it);
            } else {
                rest.push(it);
            }
        }
        match mode {
            1 => rest.sort_by(|a, c| {
                a.name
                    .to_lowercase()
                    .cmp(&c.name.to_lowercase())
            }),
            2 => rest.sort_by(|a, c| item_type_key(&a.path).cmp(&item_type_key(&c.path))),
            3 => rest.sort_by(|a, c| item_mtime(&a.path).cmp(&item_mtime(&c.path))),
            4 => rest.sort_by_key(|it| stats.get(&it.path.to_lowercase()).map(|v| v.0).unwrap_or(0)),
            5 => rest.sort_by(|a, c| {
                let ta = stats.get(&a.path.to_lowercase()).map(|v| v.1).unwrap_or(0);
                let tc = stats.get(&c.path.to_lowercase()).map(|v| v.1).unwrap_or(0);
                tc.cmp(&ta)
            }),
            _ => {}
        }
        if desc {
            rest.reverse();
        }
        pinned.extend(rest);
        b.items = pinned;
        b.scroll = 0;
        b.scroll_show_until = 0;
        b.hover = None;
    }

    unsafe fn toggle_pin(&mut self, box_idx: usize, item_idx: usize) {
        let Some(it) = self.boxes.get_mut(box_idx).and_then(|b| b.items.get_mut(item_idx)) else {
            return;
        };
        it.pinned = !it.pinned;
        let pinned_now = it.pinned;
        let path = it.path.clone();
        let low = path.to_lowercase();
        if pinned_now {
            if !self.boxes[box_idx]
                .pin_paths
                .iter()
                .any(|p| p.eq_ignore_ascii_case(&path))
            {
                self.boxes[box_idx].pin_paths.push(path);
            }
        } else {
            self.boxes[box_idx]
                .pin_paths
                .retain(|p| p.to_lowercase() != low);
        }
        self.reorder_box(box_idx);
        self.persist();
        self.render_box(box_idx);
    }

    unsafe fn delete_item_recycle(&mut self, box_idx: usize, item_idx: usize) {
        let Some((path, name)) = self
            .boxes
            .get(box_idx)
            .and_then(|b| b.items.get(item_idx))
            .map(|it| (it.path.clone(), it.name.clone()))
        else {
            return;
        };
        let mut from = wide(&path);
        from.push(0);
        let mut fop: SHFILEOPSTRUCTW = zeroed();
        fop.hwnd = self.boxes[box_idx].hwnd;
        fop.wFunc = FO_DELETE;
        fop.pFrom = from.as_ptr();
        fop.fFlags = FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_SILENT | FOF_NOERRORUI;
        let r = SHFileOperationW(&mut fop);
        if r == 0 && !Path::new(&path).exists() {
            crate::log(&format!("桌面整理: 已移入回收站 {}", name));
            self.remove_item(box_idx, item_idx);
        } else {
            crate::log(&format!("桌面整理: 移到回收站失败 code={}", r));
        }
    }

    unsafe fn set_locked(&mut self, idx: usize, locked: bool) {
        if idx >= self.boxes.len() {
            return;
        }
        if locked {
            self.boxes[idx].drag_mode = 0;
        }
        self.boxes[idx].locked = locked;
        self.persist();
        self.render_box(idx);
    }

    unsafe fn set_sort_mode(&mut self, idx: usize, mode: u8) {
        if idx >= self.boxes.len() {
            return;
        }
        self.boxes[idx].sort_mode = mode;
        self.reorder_box(idx);
        self.persist();
        self.render_box(idx);
    }

    unsafe fn set_sort_desc(&mut self, idx: usize, desc: bool) {
        if idx >= self.boxes.len() {
            return;
        }
        self.boxes[idx].sort_desc = desc;
        self.reorder_box(idx);
        self.persist();
        self.render_box(idx);
    }

    unsafe fn set_icon_size(&mut self, idx: usize, size: u8) {
        if idx >= self.boxes.len() {
            return;
        }
        self.boxes[idx].icon_size = size.min(2);
        self.boxes[idx].scroll = 0;
        self.refresh_box(idx);
        self.persist();
        self.render_box(idx);
    }

    unsafe fn delete_box(&mut self, idx: usize) {
        if idx >= self.boxes.len() {
            return;
        }
        let editing_this = self
            .edit
            .as_ref()
            .map(|e| match &e.target {
                EditTarget::BoxTitle(b) | EditTarget::BoxItem(b, _) => *b == idx,
                EditTarget::DIcon(_) => false,
            })
            .unwrap_or(false);
        if editing_this {
            self.finish_rename(true);
        }
        self.destroy_window(idx);
        let _b = self.boxes.remove(idx);
        self.persist();
    }

    /// 一键整理桌面：按 文件夹/文档/图片/其他 自动建自动分类格子并收纳
    unsafe fn tidy_desktop(&mut self) -> String {
        let all = collect_desktop_paths();
        let mut groups: Vec<Vec<String>> = vec![Vec::new(); 8];
        for p in &all {
            let k = classify_desktop_path(p) as usize;
            if matches!(k, 1 | 2 | 7 | 4) {
                groups[k].push(p.clone());
            }
        }
        let mut created = 0usize;
        if !groups[1].is_empty() && !self.boxes.iter().any(|b| b.kind == 1) {
            let idx = self.new_box_with("文件夹", Vec::new());
            self.boxes[idx].kind = 1;
            created += 1;
        }
        let combo_needed = [2usize, 7, 4].iter().any(|&k| !groups[k].is_empty());
        if combo_needed && !self.boxes.iter().any(|b| b.kind == 5) {
            let idx = self.new_box_with("其他", Vec::new());
            self.boxes[idx].kind = 5;
            self.boxes[idx].group = if !groups[2].is_empty() {
                0
            } else if !groups[7].is_empty() {
                1
            } else {
                2
            };
            created += 1;
        }
        let mut auto_kinds: Vec<u8> = Vec::new();
        for b in self.boxes.iter() {
            if b.kind == 1 {
                auto_kinds.push(1);
            } else if b.kind == 5 {
                auto_kinds.extend_from_slice(&[2, 7, 4]);
            } else if matches!(b.kind, 2 | 3 | 4 | 7) {
                auto_kinds.push(b.kind);
            }
        }
        let all_lower: HashSet<String> = all.iter().map(|p| p.to_lowercase()).collect();
        for b in self.boxes.iter_mut() {
            if b.kind == 0 || b.kind == 6 {
                b.items.retain(|it| {
                    let is_desk = all_lower.contains(&it.path.to_lowercase());
                    let k = classify_desktop_path(&it.path);
                    !(is_desk && auto_kinds.contains(&k))
                });
            }
        }
        self.sync_auto_boxes();
        self.persist();
        let mut parts = Vec::new();
        let mut total = 0usize;
        for (k, label) in [(1usize, "文件夹"), (2, "文档"), (7, "程序脚本"), (4, "其他")] {
            if !groups[k].is_empty() {
                total += groups[k].len();
                parts.push(format!("{} {} 项", label, groups[k].len()));
            }
        }
        crate::write_cfg_flag(CFG_ENABLED, true);
        if total == 0 {
            crate::log("桌面整理: 一键整理桌面（桌面没有项目）");
            "桌面上没有可整理的项目。".to_string()
        } else {
            crate::log(&format!(
                "桌面整理: 一键整理桌面 {}，新建 {} 个自动格子",
                parts.join("、"),
                created
            ));
            format!(
                "已按类型整理桌面：{}。
新建 {} 个自动分类格子；之后桌面新增/删除项目会自动同步。
桌面快捷方式图标会保留在桌面上，需要隐藏可用右键「隐藏桌面图标」。",
                parts.join("、"),
                created
            )
        }
    }

    unsafe fn new_box_with(&mut self, title: &str, paths: Vec<String>) -> usize {
        let w = self.px(DEFAULT_W_DIP);
        let h = self.px(DEFAULT_H_DIP);
        let (_, work) = crate::monitor_rect_from_point(0, 0);
        let margin = self.px(44.0);
        let step = self.px(36.0);
        let gap = self.gap();
        let mut x = work.left + margin;
        let mut y = work.top + margin;
        for _ in 0..40 {
            let overlaps = self.boxes.iter().any(|b| {
                let sep_x = x + w + gap <= b.x || b.x + b.w + gap <= x;
                let sep_y = y + h + gap <= b.y || b.y + b.h + gap <= y;
                !(sep_x || sep_y)
            });
            if !overlaps {
                break;
            }
            x += step;
            if x + w > work.right - margin {
                x = work.left + margin;
                y += step;
            }
            if y + h > work.bottom - margin {
                y = work.top + margin;
            }
        }
        self.boxes.push(BoxState {
            hwnd: null_mut(),
            x,
            y,
            w,
            h,
            title: title.to_string(),
            items: Vec::new(),
            locked: false,
            sort_mode: 5,
            sort_desc: false,
            arranged: false,
            icon_size: 1,
            kind: 0,
            group: 0,
            tab_order: [0, 1, 2],
            tab_anim_x: [0.0; 3],
            tab_anim_init: false,
            tab_dragging: false,
            tab_drag_group: 0,
            tab_drag_grab: 0,
            tab_anim_last_ms: 0,
            drag_start_ms: 0,
            map_root: String::new(),
            map_sub: String::new(),
            scroll: 0,
            scroll_show_until: 0,
            grip_hover: false,
            hover: None,
            multi_sel: Vec::new(),
            sel_anchor: None,
            sel_flash_until: 0,
            extra_items: Vec::new(),
            pin_paths: Vec::new(),
            notice_start: 0,
            drop_target: None,
            drop_box_hover: false,
            browse: None,
            marquee: None,
            drag_mode: 0,
            drag_off: (0, 0),
            drag_from: 0,
            resize_cursor: (0, 0),
            resize_size: (0, 0),
            glass: GlassRenderer::new(),
            last_render: 0,
        });
        let idx = self.boxes.len() - 1;
        if self.enabled {
            self.create_window_for(idx);
        }
        for p in paths {
            self.add_item_path(idx, p);
        }
        self.persist();
        idx
    }

    unsafe fn new_box(&mut self) -> usize {
        let n = self.boxes.len() + 1;
        self.new_box_with(&format!("桌面格子 {}", n), Vec::new())
    }

    unsafe fn activate_edit(&self, edit: HWND) {
        let fg = GetForegroundWindow();
        let mut pid: DWORD = 0;
        let fg_tid = if fg.is_null() {
            0
        } else {
            GetWindowThreadProcessId(fg, &mut pid)
        };
        let cur_tid = GetCurrentThreadId();
        let attached =
            fg_tid != 0 && fg_tid != cur_tid && AttachThreadInput(cur_tid, fg_tid, 1) != 0;
        SetForegroundWindow(edit);
        SetFocus(edit);
        if attached {
            AttachThreadInput(cur_tid, fg_tid, 0);
        }
    }

    /// 顶层弹出式 EDIT：格子/桌面图标都是 UpdateLayeredWindow 分层窗口，子控件不会被绘制，
    /// 所以重命名输入框必须是独立顶层窗口
    unsafe fn create_popup_edit(&self, x: i32, y: i32, w: i32, h: i32, text: &str) -> HWND {
        let cls = wide("EDIT");
        let wt = wide(text);
        let edit = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
            cls.as_ptr(),
            wt.as_ptr(),
            WS_POPUP | WS_VISIBLE | WS_BORDER | ES_AUTOHSCROLL,
            x,
            y,
            w,
            h,
            null_mut(),
            null_mut(),
            self.hinst,
            null_mut(),
        );
        if edit.is_null() {
            return null_mut();
        }
        SendMessageW(edit, WM_SETFONT, self.font_edit as usize, 1);
        edit
    }

    unsafe fn select_name_stem(&self, edit: HWND, path: &str, actual_name: &str) {
        let total_len = actual_name.encode_utf16().count();
        let stem_len = if Path::new(path).is_file() {
            Path::new(path)
                .file_stem()
                .and_then(|s| s.to_str())
                .map(|s| s.encode_utf16().count())
                .unwrap_or(0)
        } else {
            0
        };
        if stem_len > 0 && stem_len < total_len {
            SendMessageW(edit, EM_SETSEL, 0, stem_len as isize);
        } else {
            SendMessageW(edit, EM_SETSEL, 0, -1);
        }
    }

    unsafe fn begin_rename(&mut self, idx: usize) {
        if idx >= self.boxes.len() {
            return;
        }
        if self.edit.is_some() {
            self.finish_rename(true);
        }
        let hwnd = self.boxes[idx].hwnd;
        if hwnd.is_null() {
            return;
        }
        let title = self.boxes[idx].title.clone();
        let w = self.boxes[idx].w;
        let mut rc = RECT::default();
        GetWindowRect(hwnd, &mut rc);
        let x = self.px(12.0);
        let y = self.px(6.0);
        let ew = (w - self.px(24.0)).max(self.px(60.0));
        let eh = self.px(26.0);
        let edit = self.create_popup_edit(rc.left + x, rc.top + y, ew, eh, &title);
        if edit.is_null() {
            return;
        }
        let old = SetWindowLongPtrW(edit, GWLP_WNDPROC, edit_wndproc as isize);
        self.edit = Some(EditState {
            hwnd: edit,
            target: EditTarget::BoxTitle(idx),
            old_proc: old,
        });
        self.activate_edit(edit);
        SendMessageW(edit, EM_SETSEL, 0, -1);
        self.render_box(idx);
    }

    unsafe fn begin_item_rename(&mut self, idx: usize, item_idx: usize) {
        if idx >= self.boxes.len() || item_idx >= self.boxes[idx].items.len() {
            return;
        }
        if self.edit.is_some() {
            self.finish_rename(true);
        }
        let hwnd = self.boxes[idx].hwnd;
        if hwnd.is_null() {
            return;
        }
        let path = self.boxes[idx].items[item_idx].path.clone();
        if is_recycle_path(&path) || !Path::new(&path).exists() {
            crate::show_tip(
                "这个项目不支持重命名，或原位置已不存在。",
                "重命名",
                self.scale,
                self.dpi,
            );
            return;
        }
        let actual_name = Path::new(&path)
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_string();
        if actual_name.is_empty() {
            return;
        }
        let (title_h, pad, cell_w, cell_h, icon_sz, cols, _) = self.layout_metrics(
            self.boxes[idx].w,
            self.boxes[idx].h,
            &self.boxes[idx].items,
            self.boxes[idx].icon_size,
            self.boxes[idx].kind,
        );
        let tab_h = self.tab_bar_h(self.boxes[idx].kind);
        let view_top = title_h + tab_h + self.px(4.0);
        let col = (item_idx as i32) % cols.max(1);
        let row = (item_idx as i32) / cols.max(1);
        let cell_x = pad + col * cell_w;
        let cell_y = view_top + row * cell_h - self.boxes[idx].scroll;
        let icon_y = cell_y + self.px(6.0);
        let lab_top = icon_y + icon_sz + self.px(3.0);
        let x = cell_x + self.px(3.0);
        let ew = (cell_w - self.px(6.0)).max(self.px(200.0));
        let eh = self.px(24.0);
        let y = lab_top.clamp(self.px(2.0), (self.boxes[idx].h - self.px(10.0) - eh).max(self.px(2.0)));
        let mut rc = RECT::default();
        GetWindowRect(hwnd, &mut rc);
        let edit = self.create_popup_edit(rc.left + x, rc.top + y, ew, eh, &actual_name);
        if edit.is_null() {
            return;
        }
        let old = SetWindowLongPtrW(edit, GWLP_WNDPROC, edit_wndproc as isize);
        self.edit = Some(EditState {
            hwnd: edit,
            target: EditTarget::BoxItem(idx, item_idx),
            old_proc: old,
        });
        self.activate_edit(edit);
        self.select_name_stem(edit, &path, &actual_name);
        self.render_box(idx);
    }

    unsafe fn begin_dicon_rename(&mut self, idx: usize) {
        if idx >= self.dicon_wins.len() {
            return;
        }
        if self.edit.is_some() {
            self.finish_rename(true);
        }
        let path = self.dicon_wins[idx].path.clone();
        if is_recycle_path(&path) || !Path::new(&path).exists() {
            crate::show_tip(
                "这个项目不支持重命名，或原位置已不存在。",
                "重命名",
                self.scale,
                self.dpi,
            );
            return;
        }
        let actual_name = Path::new(&path)
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_string();
        if actual_name.is_empty() {
            return;
        }
        let (x, y, w, icon_sz) = {
            let win = &self.dicon_wins[idx];
            (win.x, win.y, win.w, win.icon_sz)
        };
        let ew = (w - self.px(6.0)).max(self.px(200.0));
        let eh = self.px(24.0);
        let ex = x + self.px(3.0);
        let ey = y + self.px(4.0) + icon_sz;
        let edit = self.create_popup_edit(ex, ey, ew, eh, &actual_name);
        if edit.is_null() {
            return;
        }
        let old = SetWindowLongPtrW(edit, GWLP_WNDPROC, edit_wndproc as isize);
        self.edit = Some(EditState {
            hwnd: edit,
            target: EditTarget::DIcon(path.clone()),
            old_proc: old,
        });
        self.activate_edit(edit);
        self.select_name_stem(edit, &path, &actual_name);
        let ptr: *const DIconWin = &self.dicon_wins[idx];
        self.render_dicon(unsafe { &*ptr });
    }

    unsafe fn finish_rename(&mut self, commit: bool) {
        let Some((hwnd, target)) = self.edit.as_ref().map(|e| (e.hwnd, e.target.clone())) else {
            return;
        };
        // 读取文本时 self.edit 必须仍指向该 EDIT：GetWindowText* 会重入 edit_wndproc，
        // 需要它把 WM_GETTEXT/WM_GETTEXTLENGTH 转发给原 EDIT 窗口过程；
        // 若先 take()，重入时会落到 DefWindowProcW 导致文本读成空、回车提交永远不生效。
        let mut text = String::new();
        if commit {
            let n = GetWindowTextLengthW(hwnd);
            if n > 0 {
                let mut buf = vec![0u16; n as usize + 1];
                let m = GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
                if m > 0 {
                    text = String::from_utf16_lossy(&buf[..m as usize]).trim().to_string();
                }
            }
        }
        self.edit = None;
        let _ = DestroyWindow(hwnd);
        match target {
            EditTarget::BoxTitle(bi) => {
                if commit && !text.is_empty() && bi < self.boxes.len() {
                    self.boxes[bi].title = text;
                    self.persist();
                }
                if bi < self.boxes.len() {
                    self.render_box(bi);
                }
            }
            EditTarget::BoxItem(bi, ii) => {
                if commit && !text.is_empty() && bi < self.boxes.len() {
                    if let Some(old_path) = self
                        .boxes
                        .get(bi)
                        .and_then(|b| b.items.get(ii))
                        .map(|it| it.path.clone())
                    {
                        if let Err(msg) = self.rename_item_path(&old_path, &text) {
                            crate::show_tip(&msg, "重命名失败", self.scale, self.dpi);
                        }
                    }
                }
                if bi < self.boxes.len() {
                    self.render_box(bi);
                }
            }
            EditTarget::DIcon(old_path) => {
                if commit && !text.is_empty() {
                    if let Err(msg) = self.rename_item_path(&old_path, &text) {
                        crate::show_tip(&msg, "重命名失败", self.scale, self.dpi);
                    }
                }
                self.dicon_sig = 0;
                self.refresh_dicons();
            }
        }
    }

    unsafe fn rename_item_path(&mut self, old_path: &str, new_name: &str) -> Result<(), String> {
        if new_name.is_empty()
            || new_name == "."
            || new_name == ".."
            || new_name.chars().any(|c| matches!(c, '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|'))
        {
            return Err("文件名包含无效字符，请重新输入。".to_string());
        }
        if is_recycle_path(old_path) || !Path::new(old_path).exists() {
            return Err("原项目已不存在，无法重命名。".to_string());
        }
        let actual_old = Path::new(old_path)
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("");
        if new_name == actual_old {
            return Ok(());
        }
        let parent = match Path::new(old_path).parent() {
            Some(p) => p,
            None => return Err("无法定位项目所在目录。".to_string()),
        };
        let new_path = parent.join(new_name);
        let new_path_s = new_path.to_string_lossy().to_string();
        if new_path.exists() && !old_path.eq_ignore_ascii_case(&new_path_s) {
            return Err("当前位置已存在同名项目。".to_string());
        }
        let wo = wide(old_path);
        let wn = wide(&new_path_s);
        let ok = MoveFileExW(wo.as_ptr(), wn.as_ptr(), 0);
        if ok == 0 {
            return Err(format!("重命名失败（错误码 {}）", GetLastError()));
        }
        self.apply_item_path_change(old_path, &new_path_s);
        crate::log(&format!("桌面整理: 重命名 {} -> {}", actual_old, new_name));
        Ok(())
    }

    unsafe fn apply_item_path_change(&mut self, old_path: &str, new_path: &str) {
        let old_low = old_path.to_lowercase();
        let new_low = new_path.to_lowercase();
        let icon_px: Vec<i32> = self
            .boxes
            .iter()
            .map(|b| self.px(icon_dip_for_size(b.icon_size)))
            .collect();
        let mut changed: Vec<usize> = Vec::new();
        for (bi, b) in self.boxes.iter_mut().enumerate() {
            let mut box_changed = false;
            for it in b.items.iter_mut() {
                if it.path.to_lowercase() == old_low {
                    let (name, icon) = load_item_icon(new_path, icon_px[bi]);
                    it.path = new_path.to_string();
                    it.name = name;
                    it.icon = icon;
                    it.disp_name.clear();
                    it.disp_w = 0;
                    box_changed = true;
                }
            }
            for p in b.multi_sel.iter_mut() {
                if *p == old_low {
                    *p = new_low.clone();
                }
            }
            for p in b.extra_items.iter_mut() {
                if p.to_lowercase() == old_low {
                    *p = new_path.to_string();
                }
            }
            for p in b.pin_paths.iter_mut() {
                if p.to_lowercase() == old_low {
                    *p = new_path.to_string();
                }
            }
            if box_changed {
                changed.push(bi);
            }
        }
        if let Some(v) = self.open_stats.remove(&old_low) {
            self.open_stats.insert(new_low.clone(), v);
            self.persist_open_stats();
        }
        if let Some(v) = self.dicon_manual.remove(&old_low) {
            self.dicon_manual.insert(new_low.clone(), v);
            self.persist_dicon_manual();
        }
        if self.unboxed.remove(&old_low) {
            self.unboxed.insert(new_low.clone());
            self.persist_unboxed();
        }
        if self.drag_path == old_low {
            self.drag_path = new_low;
        }
        self.dicon_sig = 0;
        let any_changed = !changed.is_empty();
        for bi in &changed {
            self.reorder_box(*bi);
        }
        if any_changed {
            self.persist();
        }
        for bi in changed {
            self.render_box(bi);
        }
    }

    fn tab_bar_h(&self, kind: u8) -> i32 {
        if kind == 5 {
            self.px(30.0)
        } else {
            0
        }
    }

    fn tab_positions(&self, w: i32, order: [u8; 3]) -> [(i32, i32); 3] {
        let gap = self.px(TAB_GAP_DIP);
        let widths = [
            self.px(GROUP_TABS[order[0] as usize].1),
            self.px(GROUP_TABS[order[1] as usize].1),
            self.px(GROUP_TABS[order[2] as usize].1),
        ];
        let total = widths[0] + widths[1] + widths[2] + gap * 2;
        let mut x = ((w - total) / 2).max(self.px(PAD_DIP));
        let mut out = [(0, 0); 3];
        for p in 0..3 {
            out[p] = (x, x + widths[p]);
            x += widths[p] + gap;
        }
        out
    }

    fn tab_static_x(&self, w: i32, order: [u8; 3]) -> [f32; 3] {
        let pos = self.tab_positions(w, order);
        let mut out = [0.0f32; 3];
        for p in 0..3usize {
            out[order[p] as usize] = pos[p].0 as f32;
        }
        out
    }

    fn tab_anim_rects(&self, b: &BoxState) -> [(i32, i32); 3] {
        let static_x = self.tab_static_x(b.w, b.tab_order);
        let mut out = [(0, 0); 3];
        for g in 0..3usize {
            let x = if b.tab_anim_init {
                b.tab_anim_x[g].round() as i32
            } else {
                static_x[g].round() as i32
            };
            out[g] = (x, x + self.px(GROUP_TABS[g].1));
        }
        out
    }

    unsafe fn tick_tab_anim(&mut self, idx: usize) {
        if idx >= self.boxes.len() {
            return;
        }
        let hwnd = self.boxes[idx].hwnd;
        if hwnd.is_null() || IsWindow(hwnd) == 0 {
            return;
        }
        if self.boxes[idx].kind != 5 {
            KillTimer(hwnd, TAB_ANIM_TIMER);
            return;
        }
        if !self.boxes[idx].tab_anim_init {
            let sx = self.tab_static_x(self.boxes[idx].w, self.boxes[idx].tab_order);
            self.boxes[idx].tab_anim_x = sx;
            self.boxes[idx].tab_anim_init = true;
            self.boxes[idx].tab_anim_last_ms = GetTickCount64();
        }
        let now = GetTickCount64();
        let w = self.boxes[idx].w;
        let mut target = self.tab_static_x(w, self.boxes[idx].tab_order);
        let drag_mode = self.boxes[idx].drag_mode == 4;
        if drag_mode && now.saturating_sub(self.boxes[idx].drag_start_ms) >= 300 {
            self.boxes[idx].tab_dragging = true;
        }
        let mut changed = false;
        if drag_mode && self.boxes[idx].tab_dragging {
            let g = self.boxes[idx].tab_drag_group.min(2) as usize;
            let mut cur = POINT::default();
            GetCursorPos(&mut cur);
            ScreenToClient(hwnd, &mut cur);
            let gw = self.px(GROUP_TABS[g].1);
            let min_x = self.px(6.0);
            let max_x = (w - self.px(6.0) - gw).max(min_x);
            let desired = (cur.x - self.boxes[idx].tab_drag_grab).clamp(min_x, max_x);
            let pos = self.tab_positions(w, self.boxes[idx].tab_order);
            let center = desired as f32 + gw as f32 * 0.5;
            let mut order = self.boxes[idx].tab_order;
            let mut p = order.iter().position(|&v| v == g as u8).unwrap_or(0);
            loop {
                let mut moved = false;
                if p + 1 < 3 {
                    let nc = (pos[p + 1].0 + pos[p + 1].1) as f32 * 0.5;
                    if center > nc {
                        order.swap(p, p + 1);
                        p += 1;
                        moved = true;
                    }
                }
                if !moved && p > 0 {
                    let pc = (pos[p - 1].0 + pos[p - 1].1) as f32 * 0.5;
                    if center < pc {
                        order.swap(p, p - 1);
                        p -= 1;
                        moved = true;
                    }
                }
                if !moved {
                    break;
                }
            }
            if order != self.boxes[idx].tab_order {
                self.boxes[idx].tab_order = order;
                self.boxes[idx].drag_from = p;
                target = self.tab_static_x(w, order);
                changed = true;
            }
            if (self.boxes[idx].tab_anim_x[g] - desired as f32).abs() > 0.01 {
                changed = true;
            }
            self.boxes[idx].tab_anim_x[g] = desired as f32;
        }
        let dt = now
            .saturating_sub(self.boxes[idx].tab_anim_last_ms)
            .clamp(1, 60) as f32;
        self.boxes[idx].tab_anim_last_ms = now;
        let factor = 1.0 - (-dt / 75.0f32).exp();
        let mut moving = false;
        let dragging = drag_mode && self.boxes[idx].tab_dragging;
        for g in 0..3usize {
            if dragging && g == self.boxes[idx].tab_drag_group as usize {
                continue;
            }
            let cur = self.boxes[idx].tab_anim_x[g];
            let diff = target[g] - cur;
            if diff.abs() > 0.35 {
                self.boxes[idx].tab_anim_x[g] = cur + diff * factor;
                moving = true;
            } else if diff.abs() > 0.001 {
                self.boxes[idx].tab_anim_x[g] = target[g];
                moving = true;
            }
        }
        if changed || moving {
            self.render_box_cached(idx);
        }
        if !drag_mode && !moving {
            KillTimer(hwnd, TAB_ANIM_TIMER);
        }
    }

    fn fit_box_label(&self, name: &str, max_w: i32) -> String {
        unsafe { fit_label_two_lines(self.font_label, name, max_w) }
    }

    fn content_cell_w_px(&self, _items: &[BoxItem], icon_size: u8) -> i32 {
        // 同一图标尺寸使用统一格宽（不再随格子内名称长度变化），同列数格子宽度一致、跳档步幅一致
        let (base_dip, _) = cell_dip_for_size(icon_size);
        self.px(base_dip + 12.0)
    }

    fn snap_width_columns(&self, idx: usize, nw: i32) -> i32 {
        if idx >= self.boxes.len() {
            return nw;
        }
        let b = &self.boxes[idx];
        let pad = self.px(PAD_DIP);
        let cell_w = self.content_cell_w_px(&b.items, b.icon_size).max(1);
        let usable = (nw - 2 * pad).max(1) as f64;
        let max_cols = if b.kind == 5 || b.items.is_empty() {
            16
        } else {
            b.items.len().clamp(1, 16) as i32
        };
        let cols = ((usable / cell_w as f64).round() as i32).clamp(1, max_cols);
        (2 * pad + cols * cell_w).max(self.px(MIN_W_DIP))
    }

    fn snap_height_rows(&self, idx: usize, nh: i32) -> i32 {
        if idx >= self.boxes.len() {
            return nh;
        }
        let b = &self.boxes[idx];
        let min_h = self.px(MIN_H_DIP);
        let title_h = self.px(TITLE_H_DIP);
        let tab_h = self.tab_bar_h(b.kind);
        let view_top = title_h + tab_h + self.px(4.0);
        let (_, cell_h_dip) = cell_dip_for_size(b.icon_size);
        let cell_h = self.px(cell_h_dip);
        let icon_sz = self.px(icon_dip_for_size(b.icon_size));
        let pad_bottom = self.px(10.0);
        let compact_row = self.px(6.0) + icon_sz + self.px(3.0) + self.label_line_h;
        let snap = self.snap();
        let mut best: Option<i32> = None;
        for r in 1..=24i32 {
            // 满行高度：整行含第二行文字完整显示且不出现滚动条
            let full = view_top + r * cell_h + pad_bottom + self.px(2.0);
            // 截断高度：末尾行只显示图标和第一行文字，第二行刚好不可见
            let compact = view_top + (r - 1) * cell_h + compact_row + pad_bottom;
            for cand in [full, compact] {
                if cand < min_h || (cand - nh).abs() > snap {
                    continue;
                }
                if best.map_or(true, |v| (cand - nh).abs() < (v - nh).abs()) {
                    best = Some(cand);
                }
            }
        }
        best.unwrap_or(nh)
    }

    fn normalize_box_heights(&mut self) -> bool {
        let mut changed = false;
        for i in 0..self.boxes.len() {
            if self.boxes[i].locked {
                continue;
            }
            let h = self.snap_height_rows(i, self.boxes[i].h);
            if h != self.boxes[i].h {
                self.boxes[i].h = h;
                changed = true;
            }
        }
        changed
    }

    fn layout_metrics(
        &self,
        w: i32,
        h: i32,
        items: &[BoxItem],
        icon_size: u8,
        kind: u8,
    ) -> (i32, i32, i32, i32, i32, i32, i32) {
        // returns (title_h, pad, cell_w, cell_h, icon_sz, cols, max_scroll)
        let item_count = items.len();
        let title_h = self.px(TITLE_H_DIP);
        let tab_h = self.tab_bar_h(kind);
        let pad = self.px(PAD_DIP);
        let (_, cell_h_dip) = cell_dip_for_size(icon_size);
        let base_cell_w = self.content_cell_w_px(items, icon_size).max(1);
        let cell_h = self.px(cell_h_dip);
        let icon_sz = self.px(icon_dip_for_size(icon_size));
        let usable = (w - 2 * pad).max(1);
        let max_cols = (usable / base_cell_w).max(1);
        let cols = if item_count == 0 {
            1
        } else {
            max_cols.min(item_count as i32).max(1)
        };
        // 固定格宽（同图标尺寸一致），整个网格在格子内水平居中；多余空间留两侧，不拉长名称
        let cell_w = base_cell_w;
        let grid_w = cols * cell_w;
        let grid_pad = pad + (usable - grid_w).max(0) / 2;
        let rows = if item_count == 0 {
            0
        } else {
            (item_count as i32 + cols - 1) / cols
        };
        let view_top = title_h + tab_h + self.px(4.0);
        let view_bottom = h - self.px(10.0);
        let full_bottom = view_top + rows * cell_h;
        let mut max_scroll = (full_bottom - view_bottom).max(0);
        if max_scroll > 0 && rows > 0 {
            // 如果只是末尾行第二行文字区被裁掉（紧凑高度），且该行所有名称都是单行、图标+首行完整可见，则无需滚动条
            let compact_row = self.px(6.0) + icon_sz + self.px(3.0) + self.label_line_h;
            let compact_bottom = view_top + (rows - 1) * cell_h + compact_row;
            let last_start = ((rows - 1) * cols).max(0) as usize;
            let avail_w = (cell_w - self.px(6.0)).max(1) as f64;
            let font_px = self.px(12.0) as f64;
            let mut last_two = false;
            for it in items.iter().skip(last_start) {
                let mut tw = 0.0f64;
                for ch in it.name.chars() {
                    tw += if ch.is_ascii() { font_px * 0.58 } else { font_px };
                }
                if tw > avail_w {
                    last_two = true;
                    break;
                }
            }
            if !last_two && view_bottom + 1 >= compact_bottom {
                max_scroll = 0;
            }
        }
        (title_h, grid_pad, cell_w, cell_h, icon_sz, cols, max_scroll)
    }

    fn build_content(&self, idx: usize) -> Vec<u8> {
        let b = &self.boxes[idx];
        let w = b.w;
        let h = b.h;
        let mut content = vec![0u8; (w * h * 4) as usize];
        if w <= 0 || h <= 0 {
            return content;
        }
        let (title_h, pad, cell_w, cell_h, icon_sz, cols, _max_scroll) =
            self.layout_metrics(w, h, &b.items, b.icon_size, b.kind);
        let tab_h = self.tab_bar_h(b.kind);
        let view_top = title_h + tab_h + self.px(4.0);
        let view_bottom = h - self.px(10.0);
        // 清透玻璃：不加整格深色蒙层；文字用柔和阴影保证在亮/花壁纸上的可读性
        let shadow_off = if self.text_shadow { self.px(1.0) } else { 0 };
        let editing_title = self
            .edit
            .as_ref()
            .map(|e| matches!(&e.target, EditTarget::BoxTitle(bi) if *bi == idx))
            .unwrap_or(false);
        let editing_item = self.edit.as_ref().and_then(|e| match &e.target {
            EditTarget::BoxItem(bi, ii) if *bi == idx => Some(*ii),
            _ => None,
        });
        {
            // title text
            let sub_title_path: Option<&str> = if b.kind == 6 {
                if b.map_sub.is_empty() {
                    None
                } else {
                    Some(b.map_sub.as_str())
                }
            } else {
                b.browse.as_ref().map(|br| br.cur.as_str())
            };
            let title_text = if let Some(sp) = sub_title_path {
                let sub = Path::new(sp)
                    .file_name()
                    .map(|s| s.to_string_lossy().to_string())
                    .unwrap_or_default();
                if sub.is_empty() {
                    b.title.clone()
                } else {
                    format!("{} / {}", b.title, sub)
                }
            } else {
                b.title.clone()
            };
            let back_rect = self.map_back_rect(idx);
            if let Some((bx1, by1, bx2, by2)) = back_rect {
                blend_round_rect(
                    &mut content,
                    w,
                    h,
                    bx1 as f32,
                    by1 as f32,
                    bx2 as f32,
                    by2 as f32,
                    self.px(8.0) as f32,
                    (0xFF, 0xFF, 0xFF),
                    0.22,
                );
                let br = RECT {
                    left: bx1,
                    top: by1,
                    right: bx2,
                    bottom: by2,
                };
                let br_sh = RECT {
                    left: br.left + shadow_off,
                    top: br.top + shadow_off,
                    right: br.right + shadow_off,
                    bottom: br.bottom + shadow_off,
                };
                unsafe {
                    draw_text_content(
                        &mut content,
                        w,
                        h,
                        "‹ 返回",
                        self.font_label,
                        (0, 0, 0),
                        &br_sh,
                        DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
                        0,
                        h,
                        if self.text_shadow { 0.5 } else { 0.0 },
                    );
                    draw_text_content(
                        &mut content,
                        w,
                        h,
                        "‹ 返回",
                        self.font_label,
                        (0xFF, 0xFF, 0xFF),
                        &br,
                        DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
                        0,
                        h,
                        1.0,
                    );
                }
            }
            let tr = RECT {
                left: if back_rect.is_some() { pad + self.px(64.0) } else { pad },
                top: 0,
                right: w - pad,
                bottom: title_h,
            };
            let tr_sh = RECT {
                left: tr.left + shadow_off,
                top: tr.top + shadow_off,
                right: tr.right + shadow_off,
                bottom: tr.bottom + shadow_off,
            };
            if !editing_title {
                unsafe {
                    draw_text_content(
                        &mut content,
                        w,
                        h,
                        &title_text,
                        self.font_title,
                        (0, 0, 0),
                        &tr_sh,
                        DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX | DT_END_ELLIPSIS,
                        0,
                        h,
                        if self.text_shadow { 0.55 } else { 0.0 },
                    );
                    draw_text_content(
                        &mut content,
                        w,
                        h,
                        &title_text,
                        self.font_title,
                        (0xF7, 0xFA, 0xFF),
                        &tr,
                        DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX | DT_END_ELLIPSIS,
                        0,
                        h,
                        1.0,
                    );
                }
            }
            // separator line
            fill_alpha(
                &mut content,
                w,
                h,
                pad,
                title_h - 1,
                w - pad,
                title_h,
                (0x9A, 0xA8, 0xC8),
                0.22,
            );
            if b.kind == 5 {
                // 分组标签栏：动画位置由 tab_anim_x 驱动；拖动中的标签最后绘制在最上层
                let rects = self.tab_anim_rects(b);
                let mut draw_list: Vec<usize> = (0..3).collect();
                let dragging_tab = b.drag_mode == 4 && b.tab_dragging;
                if dragging_tab {
                    let dg = b.tab_drag_group.min(2) as usize;
                    draw_list.retain(|&g| g != dg);
                    draw_list.push(dg);
                }
                for gi in draw_list {
                    let (label, _) = GROUP_TABS[gi];
                    let (tx, tx2) = rects[gi];
                    let tr_tab = RECT { left: tx, top: title_h, right: tx2, bottom: title_h + tab_h };
                    let active = b.group == gi as u8;
                    let dragged = dragging_tab && gi == b.tab_drag_group as usize;
                    if active || dragged {
                        let alpha = if dragged && !active { 0.15 } else if dragged { 0.30 } else { 0.22 };
                        blend_round_rect(&mut content, w, h, (tx + self.px(3.0)) as f32, (title_h + self.px(3.0)) as f32, (tx2 - self.px(3.0)) as f32, (title_h + tab_h - self.px(3.0)) as f32, self.px(8.0) as f32, (0xFF, 0xFF, 0xFF), alpha);
                    }
                    unsafe {
                        draw_text_content(&mut content, w, h, label, self.font_label, (0, 0, 0), &RECT { left: tr_tab.left + shadow_off, top: tr_tab.top + shadow_off, right: tr_tab.right + shadow_off, bottom: tr_tab.bottom + shadow_off }, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX, title_h, title_h + tab_h, if self.text_shadow { 0.5 } else { 0.0 });
                        let col = if active { (0xFF, 0xFF, 0xFF) } else { (0xC4, 0xCE, 0xE6) };
                        draw_text_content(&mut content, w, h, label, self.font_label, col, &tr_tab, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX, title_h, title_h + tab_h, if active { 1.0 } else { 0.72 });
                    }
                }
            }
            if b.items.is_empty() {
                let r = RECT {
                    left: pad,
                    top: view_top + self.px(8.0),
                    right: w - pad,
                    bottom: view_bottom,
                };
                let r_sh = RECT {
                    left: r.left + shadow_off,
                    top: r.top + shadow_off,
                    right: r.right + shadow_off,
                    bottom: r.bottom + shadow_off,
                };
                unsafe {
                    draw_text_content(
                        &mut content,
                        w,
                        h,
                        "拖动桌面文件到这里\n或右键「添加文件…」",
                        self.font_hint,
                        (0, 0, 0),
                        &r_sh,
                        DT_CENTER | DT_VCENTER | DT_WORDBREAK | DT_NOPREFIX,
                        0,
                        h,
                        if self.text_shadow { 0.5 } else { 0.0 },
                    );
                    draw_text_content(
                        &mut content,
                        w,
                        h,
                        "拖动桌面文件到这里\n或右键「添加文件…」",
                        self.font_hint,
                        (0xEC, 0xF1, 0xFA),
                        &r,
                        DT_CENTER | DT_VCENTER | DT_WORDBREAK | DT_NOPREFIX,
                        0,
                        h,
                        0.95,
                    );
                }
            } else {
                let sel_set: HashSet<String> = b.multi_sel.iter().cloned().collect();
                for (i, it) in b.items.iter().enumerate() {
                    let col = (i as i32) % cols;
                    let row = (i as i32) / cols;
                    let cell_x = pad + col * cell_w;
                    let cell_y = view_top + row * cell_h - b.scroll;
                    if cell_y + cell_h < view_top || cell_y > view_bottom {
                        continue;
                    }
                    let is_sel = sel_set.contains(&it.path.to_lowercase());
                    let is_drop = b.drop_target == Some(i);
                    if is_sel || is_drop || b.hover == Some(i) {
                        let rgb = if is_drop {
                            (0x6E, 0xA8, 0xFF)
                        } else if is_sel {
                            (0x9B, 0xBA, 0xFF)
                        } else {
                            (0x8C, 0xA5, 0xE0)
                        };
                        let alpha = if is_drop {
                            0.36
                        } else if is_sel {
                            0.26
                        } else {
                            0.14
                        };
                        blend_round_rect(
                            &mut content,
                            w,
                            h,
                            (cell_x + self.px(4.0)) as f32,
                            (cell_y + self.px(2.0)) as f32,
                            (cell_x + cell_w - self.px(4.0)) as f32,
                            (cell_y + cell_h - self.px(2.0)) as f32,
                            self.px(10.0) as f32,
                            rgb,
                            alpha,
                        );
                        if is_drop {
                            blend_round_ring(
                                &mut content,
                                w,
                                h,
                                (cell_x + self.px(4.0)) as f32,
                                (cell_y + self.px(2.0)) as f32,
                                (cell_x + cell_w - self.px(4.0)) as f32,
                                (cell_y + cell_h - self.px(2.0)) as f32,
                                self.px(10.0) as f32,
                                self.px(2.0).max(1) as f32,
                                (0x8F, 0xC4, 0xFF),
                                0.9,
                            );
                        }
                    }
                    let icon_x = cell_x + (cell_w - icon_sz) / 2;
                    let icon_y = cell_y + self.px(6.0);
                    blend_icon_content(
                        &mut content,
                        w,
                        h,
                        &it.icon,
                        icon_sz,
                        icon_x,
                        icon_y,
                        view_top,
                        view_bottom,
                    );
                    let lab_top = icon_y + icon_sz + self.px(3.0);
                    let lr = RECT {
                        left: cell_x + self.px(3.0),
                        top: lab_top,
                        right: cell_x + cell_w - self.px(3.0),
                        bottom: cell_y + cell_h - self.px(2.0),
                    };
                    let lr_sh = RECT {
                        left: lr.left + shadow_off,
                        top: lr.top + shadow_off,
                        right: lr.right + shadow_off,
                        bottom: lr.bottom + shadow_off,
                    };
                    let disp_name: &str = if !it.disp_name.is_empty() {
                        it.disp_name.as_str()
                    } else {
                        it.name.as_str()
                    };
                    if editing_item != Some(i) {
                        unsafe {
                            draw_text_content(
                                &mut content,
                                w,
                                h,
                                disp_name,
                                self.font_label,
                                (0, 0, 0),
                                &lr_sh,
                                DT_CENTER | DT_WORDBREAK | DT_NOPREFIX,
                                view_top,
                                view_bottom,
                                if self.text_shadow { 0.65 } else { 0.0 },
                            );
                            draw_text_content(
                                &mut content,
                                w,
                                h,
                                disp_name,
                                self.font_label,
                                (0xF4, 0xF7, 0xFF),
                                &lr,
                                DT_CENTER | DT_WORDBREAK | DT_NOPREFIX,
                                view_top,
                                view_bottom,
                                1.0,
                            );
                        }
                    }
                }
            }
            // scrollbar
            let (_, _, _, _, _, _, max_scroll) =
                self.layout_metrics(w, h, &b.items, b.icon_size, b.kind);
            if max_scroll > 0 && unsafe { GetTickCount64() } <= b.scroll_show_until {
                let bar_x = w - self.px(5.0);
                let track_top = title_h + tab_h + self.px(4.0);
                let track_bottom = h - self.px(8.0);
                let track_h = (track_bottom - track_top).max(1);
                let total_h = track_h + max_scroll;
                let thumb_h = ((track_h as i64 * track_h as i64) / total_h as i64)
                    .max(self.px(18.0) as i64) as i32;
                let thumb_y = track_top
                    + ((track_h - thumb_h) as i64 * b.scroll as i64 / max_scroll.max(1) as i64)
                        as i32;
                blend_round_rect(
                    &mut content,
                    w,
                    h,
                    bar_x as f32,
                    thumb_y as f32,
                    (w - self.px(1.0)) as f32,
                    (thumb_y + thumb_h) as f32,
                    self.px(2.0) as f32,
                    (0xC8, 0xD4, 0xF0),
                    0.30,
                );
            }
            // resize grip (diagonal ticks)
            if !b.locked && b.grip_hover {
            let r = self.px(RESIZE_DIP);
            for k in 0..3i32 {
                let off = k * self.px(4.0);
                fill_alpha(
                    &mut content,
                    w,
                    h,
                    w - r + off + self.px(3.0),
                    h - self.px(3.5),
                    w - self.px(3.0),
                    h - self.px(2.5),
                    (0xB8, 0xC4, 0xE0),
                    0.45,
                );
                fill_alpha(
                    &mut content,
                    w,
                    h,
                    w - self.px(3.5),
                    h - r + off + self.px(3.0),
                    w - self.px(2.5),
                    h - self.px(3.0),
                    (0xB8, 0xC4, 0xE0),
                    0.45,
                );
            }
            }
        }
        let radius = self.px(self.box_radius_dip) as f32;
        let ring_w = self.px(2.5).max(2) as f32;
        if b.drop_box_hover {
            blend_round_rect(
                &mut content,
                w,
                h,
                0.0,
                0.0,
                w as f32,
                h as f32,
                radius,
                (0x6E, 0xA8, 0xFF),
                0.07,
            );
            blend_round_ring(
                &mut content,
                w,
                h,
                1.5,
                1.5,
                w as f32 - 1.5,
                h as f32 - 1.5,
                (radius - 1.5).max(1.0),
                ring_w,
                (0x6E, 0xA8, 0xFF),
                0.80,
            );
        }
        if b.notice_start != 0 {
            let elapsed = unsafe { GetTickCount64() }.saturating_sub(b.notice_start);
            if elapsed < AUTO_NOTICE_MS {
                let phase = (elapsed % 600) as f32 / 600.0;
                let pulse = if phase < 0.5 {
                    (phase * 2.0 * std::f32::consts::PI).sin()
                } else {
                    0.0
                };
                if pulse > 0.01 {
                    blend_round_rect(
                        &mut content,
                        w,
                        h,
                        0.0,
                        0.0,
                        w as f32,
                        h as f32,
                        radius,
                        (0x8F, 0xC4, 0xFF),
                        0.10 * pulse,
                    );
                    blend_round_ring(
                        &mut content,
                        w,
                        h,
                        1.5,
                        1.5,
                        w as f32 - 1.5,
                        h as f32 - 1.5,
                        (radius - 1.5).max(1.0),
                        ring_w,
                        (0x9E, 0xCC, 0xFF),
                        0.92 * pulse,
                    );
                }
            }
        }
        content
    }

    unsafe fn render_box(&mut self, idx: usize) {
        self.render_box_impl(idx, true);
    }

    unsafe fn render_box_cached(&mut self, idx: usize) {
        self.render_box_impl(idx, false);
    }

    unsafe fn render_box_impl(&mut self, idx: usize, allow_capture: bool) {
        if idx >= self.boxes.len() {
            return;
        }
        let hwnd = self.boxes[idx].hwnd;
        if hwnd.is_null() || IsWindow(hwnd) == 0 {
            return;
        }
        let (w, h, x, y, kind) = {
            let b = &self.boxes[idx];
            (b.w, b.h, b.x, b.y, b.kind)
        };
        if allow_capture && box_occluded(hwnd, x, y, w, h) {
            // 被上层窗口遮挡时不抓屏、不缓存上层应用画面（防止关闭/最小化后露黑底）
            self.boxes[idx].last_render = GetTickCount64();
            return;
        }
        if kind == 5 && !self.boxes[idx].tab_anim_init {
            let sx = self.tab_static_x(w, self.boxes[idx].tab_order);
            self.boxes[idx].tab_anim_x = sx;
            self.boxes[idx].tab_anim_init = true;
            self.boxes[idx].tab_anim_last_ms = GetTickCount64();
        }
        let (_, _, cell_w, _, _, _, max_scroll) =
            self.layout_metrics(
                w,
                h,
                &self.boxes[idx].items,
                self.boxes[idx].icon_size,
                self.boxes[idx].kind,
            );
        if self.boxes[idx].scroll > max_scroll {
            self.boxes[idx].scroll = max_scroll;
        }
        if self.boxes[idx].scroll < 0 {
            self.boxes[idx].scroll = 0;
        }
        let label_w = cell_w - self.px(6.0);
        let updates: Vec<(usize, String)> = self.boxes[idx]
            .items
            .iter()
            .enumerate()
            .filter_map(|(k, it)| {
                if it.disp_w != label_w || (it.disp_name.is_empty() && !it.name.is_empty()) {
                    Some((k, self.fit_box_label(&it.name, label_w)))
                } else {
                    None
                }
            })
            .collect();
        for (k, sname) in updates {
            if let Some(it) = self.boxes[idx].items.get_mut(k) {
                it.disp_name = sname;
                it.disp_w = label_w;
            }
        }
        let content = self.build_content(idx);
        self.boxes[idx].glass.set_content(w, h, content);
        self.boxes[idx].glass.panel_alpha = self.panel_opacity;
        self.boxes[idx].glass.panel_refract = self.panel_refract;
        let radius = self.px(self.box_radius_dip) as f32;
        if allow_capture {
            self.boxes[idx]
                .glass
                .render_panel(hwnd, x, y, w, h, radius, self.scale as f32);
        } else {
            self.boxes[idx]
                .glass
                .render_panel_cached(hwnd, x, y, w, h, radius, self.scale as f32);
        }
        self.boxes[idx].last_render = GetTickCount64();
    }

    fn hit_item(&self, idx: usize, lx: i32, ly: i32) -> Option<usize> {
        let b = &self.boxes[idx];
        let (title_h, pad, cell_w, cell_h, _icon_sz, cols, _) =
            self.layout_metrics(b.w, b.h, &b.items, b.icon_size, b.kind);
        let view_top = title_h + self.tab_bar_h(b.kind) + self.px(4.0);
        let view_bottom = b.h - self.px(10.0);
        if ly < view_top || ly >= view_bottom || lx < pad || lx >= b.w - pad {
            return None;
        }
        let col = ((lx - pad) / cell_w).max(0);
        let row = ((ly - view_top + b.scroll) / cell_h).max(0);
        if col >= cols {
            return None;
        }
        let i = row * cols + col;
        if i >= 0 && (i as usize) < b.items.len() {
            Some(i as usize)
        } else {
            None
        }
    }

    fn box_item_rect(&self, idx: usize, item: usize) -> Option<(i32, i32, i32, i32)> {
        let b = self.boxes.get(idx)?;
        if item >= b.items.len() {
            return None;
        }
        let (title_h, pad, cell_w, cell_h, _, cols, _) =
            self.layout_metrics(b.w, b.h, &b.items, b.icon_size, b.kind);
        let view_top = title_h + self.tab_bar_h(b.kind) + self.px(4.0);
        let cols = cols.max(1);
        let col = (item as i32) % cols;
        let row = (item as i32) / cols;
        let x = pad + col * cell_w;
        let y = view_top + row * cell_h - b.scroll;
        Some((x, y, x + cell_w, y + cell_h))
    }

    /// 格子内容区空白拖动框选：实时选中与选框相交的图标，Ctrl 追加原有选中
    unsafe fn update_box_marquee(&mut self, idx: usize, mx: i32, my: i32) {
        let Some(mq) = self.boxes.get(idx).and_then(|b| b.marquee.as_ref()) else {
            return;
        };
        let (ax, ay) = mq.anchor;
        if !mq.moved && (mx - ax).abs() < 4 && (my - ay).abs() < 4 {
            return;
        }
        let base = mq.base.clone();
        if let Some(m) = self.boxes[idx].marquee.as_mut() {
            m.moved = true;
        }
        let (x1, y1, x2, y2) = (ax.min(mx), ay.min(my), ax.max(mx), ay.max(my));
        let mut sel: Vec<String> = Vec::new();
        let n = self.boxes[idx].items.len();
        for i in 0..n {
            if let Some((rx1, ry1, rx2, ry2)) = self.box_item_rect(idx, i) {
                if rx1 < x2 && rx2 > x1 && ry1 < y2 && ry2 > y1 {
                    let low = self.boxes[idx].items[i].path.to_lowercase();
                    if !sel.contains(&low) {
                        sel.push(low);
                    }
                }
            }
        }
        for p in base {
            if !sel.contains(&p) {
                sel.push(p);
            }
        }
        if self.boxes[idx].multi_sel != sel {
            self.boxes[idx].multi_sel = sel;
            self.boxes[idx].sel_anchor = None;
            self.boxes[idx].sel_flash_until = 0;
            self.render_box_cached(idx);
        }
        let (bx, by) = (self.boxes[idx].x, self.boxes[idx].y);
        self.update_marquee_window(bx + x1, by + y1, bx + x2, by + y2);
    }

    unsafe fn cancel_box_marquee(&mut self, idx: usize) {
        if idx >= self.boxes.len() {
            return;
        }
        if let Some(mq) = self.boxes[idx].marquee.take() {
            self.hide_marquee_window();
            self.boxes[idx].multi_sel = mq.base;
            self.boxes[idx].sel_anchor = None;
        }
        self.boxes[idx].sel_flash_until = 0;
        self.boxes[idx].drag_mode = 0;
        ReleaseCapture();
        self.render_box_cached(idx);
    }

    fn snap_move(&self, idx: usize, nx: i32, ny: i32, w: i32, h: i32) -> (i32, i32) {
        let snap = self.snap();
        let gap = self.gap();
        let edge = self.edge();
        let (_, work) = crate::monitor_rect_from_point(nx + w / 2, ny + h / 2);
        let mut best_x: Option<i32> = None;
        let mut best_y: Option<i32> = None;
        let mut consider_x = |v: i32| {
            let d = v - nx;
            if d.abs() <= snap && best_x.map_or(true, |c| d.abs() < (c - nx).abs()) {
                best_x = Some(v);
            }
        };
        let mut consider_y = |v: i32| {
            let d = v - ny;
            if d.abs() <= snap && best_y.map_or(true, |c| d.abs() < (c - ny).abs()) {
                best_y = Some(v);
            }
        };
        consider_x(work.left + edge);
        consider_x(work.right - w - edge);
        consider_x((work.left + work.right - w) / 2);
        consider_y(work.top + edge);
        consider_y(work.bottom - h - edge);
        consider_y((work.top + work.bottom - h) / 2);
        for (j, o) in self.boxes.iter().enumerate() {
            if j == idx {
                continue;
            }
            consider_x(o.x + o.w + gap);
            consider_x(o.x - w - gap);
            consider_x(o.x);
            consider_x(o.x + o.w - w);
            consider_x(o.x + (o.w - w) / 2);
            consider_y(o.y + o.h + gap);
            consider_y(o.y - h - gap);
            consider_y(o.y);
            consider_y(o.y + o.h - h);
            consider_y(o.y + (o.h - h) / 2);
        }
        (best_x.unwrap_or(nx), best_y.unwrap_or(ny))
    }

    fn snap_resize(&self, idx: usize, x: i32, y: i32, w: i32, h: i32) -> (i32, i32) {
        let snap = self.snap();
        let gap = self.gap();
        let edge = self.edge();
        let min_w = self.px(MIN_W_DIP);
        let min_h = self.px(MIN_H_DIP);
        let (_, work) = crate::monitor_rect_from_point(x + w / 2, y + h / 2);
        let right = x + w;
        let bottom = y + h;
        let mut best_r: Option<i32> = None;
        let mut best_b: Option<i32> = None;
        let mut consider_r = |v: i32| {
            if v < x + min_w {
                return;
            }
            let d = v - right;
            if d.abs() <= snap && best_r.map_or(true, |c| d.abs() < (c - right).abs()) {
                best_r = Some(v);
            }
        };
        let mut consider_b = |v: i32| {
            if v < y + min_h {
                return;
            }
            let d = v - bottom;
            if d.abs() <= snap && best_b.map_or(true, |c| d.abs() < (c - bottom).abs()) {
                best_b = Some(v);
            }
        };
        consider_r(work.right - edge);
        consider_b(work.bottom - edge);
        for (j, o) in self.boxes.iter().enumerate() {
            if j == idx {
                continue;
            }
            consider_r(o.x - gap);
            consider_r(o.x + o.w);
            consider_r(o.x);
            consider_b(o.y - gap);
            consider_b(o.y + o.h);
            consider_b(o.y);
        }
        (
            (best_r.unwrap_or(right) - x).max(min_w),
            (best_b.unwrap_or(bottom) - y).max(min_h),
        )
    }

    fn item_box_index(&self, path_low: &str) -> Option<(usize, usize)> {
        for (bi, b) in self.boxes.iter().enumerate() {
            if let Some(ii) = b.items.iter().position(|it| it.path.to_lowercase() == path_low) {
                return Some((bi, ii));
            }
        }
        None
    }

    /// 当前正在拖动的项目集合：若被拖动项属于多选，返回整组选中项（按格内顺序），否则只返回它自己
    fn drag_group_paths(&self, box_idx: usize) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        let Some(b) = self.boxes.get(box_idx) else {
            return out;
        };
        let sel: HashSet<String> = b.multi_sel.iter().cloned().collect();
        if b.multi_sel.len() > 1 && sel.contains(&self.drag_path) {
            for it in &b.items {
                let low = it.path.to_lowercase();
                if sel.contains(&low) {
                    out.push(it.path.clone());
                }
            }
        }
        if out.is_empty() {
            out.push(self.drag_path.clone());
        }
        out
    }

    fn any_box_at_point(&self, pt: POINT) -> Option<usize> {
        for (i, b) in self.boxes.iter().enumerate() {
            if pt.x >= b.x && pt.x < b.x + b.w && pt.y >= b.y && pt.y < b.y + b.h {
                return Some(i);
            }
        }
        None
    }

    fn mapped_box_dir(&self, idx: usize) -> String {
        let Some(b) = self.boxes.get(idx) else {
            return String::new();
        };
        if b.kind != 6 {
            return String::new();
        }
        if !b.map_sub.is_empty() {
            b.map_sub.clone()
        } else {
            b.map_root.clone()
        }
    }

    /// 鼠标所在位置的文件夹项目（任意格子，含映射格）的 (格子, 项目, 路径)
    unsafe fn folder_drop_target_at(&self, cur: POINT) -> Option<(usize, usize, String)> {
        for (bi, b) in self.boxes.iter().enumerate() {
            if cur.x < b.x || cur.x >= b.x + b.w || cur.y < b.y || cur.y >= b.y + b.h {
                continue;
            }
            let lx = cur.x - b.x;
            let ly = cur.y - b.y;
            if let Some(ii) = self.hit_item(bi, lx, ly) {
                if let Some(it) = b.items.get(ii) {
                    if Path::new(&it.path).is_dir() {
                        return Some((bi, ii, it.path.clone()));
                    }
                    return None;
                }
            }
        }
        None
    }

    /// 拖动悬停时只更新目标高亮，真正的落入在松手时执行
    unsafe fn handle_item_drag_move(&mut self, cur: POINT) {
        if self.drag_path.is_empty() {
            return;
        }
        let Some((cb, _ci)) = self.item_box_index(&self.drag_path) else {
            return;
        };
        let folder = self.folder_drop_target_at(cur);
        let box_under = self.any_box_at_point(cur);
        let mut to_render: Vec<usize> = Vec::new();
        for bi in 0..self.boxes.len() {
            let dt = folder.as_ref().and_then(|(fb, fi, _)| {
                if *fb == bi {
                    Some(*fi)
                } else {
                    None
                }
            });
            let dbh = if dt.is_none() {
                matches!(box_under, Some(tb) if tb == bi && tb != cb)
            } else {
                false
            };
            if self.boxes[bi].drop_target != dt || self.boxes[bi].drop_box_hover != dbh {
                self.boxes[bi].drop_target = dt;
                self.boxes[bi].drop_box_hover = dbh;
                if dt.is_some() || dbh {
                    self.boxes[bi].hover = None;
                }
                to_render.push(bi);
            }
        }
        for bi in to_render {
            self.render_box_cached(bi);
        }
    }

    unsafe fn clear_drop_highlights(&mut self) {
        let mut to_render: Vec<usize> = Vec::new();
        for (bi, b) in self.boxes.iter_mut().enumerate() {
            if b.drop_target.is_some() || b.drop_box_hover {
                b.drop_target = None;
                b.drop_box_hover = false;
                to_render.push(bi);
            }
        }
        for bi in to_render {
            self.render_box_cached(bi);
        }
    }

    /// 把拖动中的项目真正移入文件夹目录（跨格拖进文件夹 / 拖进映射格）
    unsafe fn move_group_into_folder(&mut self, paths: &[String], dest_dir: &str) {
        // 保留盘符根目录的尾部反斜杠（"E:\" 不能裁成 "E:"）
        let trimmed = dest_dir.trim_end_matches(['\\', '/']);
        let dest_dir = if trimmed.len() == 2 && trimmed.as_bytes()[1] == b':' {
            format!("{}\\", trimmed)
        } else {
            trimmed.to_string()
        };
        if dest_dir.is_empty() || !Path::new(&dest_dir).is_dir() {
            crate::log(&format!(
                "桌面整理: 移入文件夹失败，目标目录不存在: {}",
                dest_dir
            ));
            return;
        }
        let dest_low = dest_dir.to_lowercase();
        let mut moved_any = false;
        for p in paths {
            if !Path::new(p).exists() {
                continue;
            }
            let src_low = p.to_lowercase();
            let src_is_dir = Path::new(p).is_dir();
            if src_is_dir
                && (dest_low == src_low
                    || dest_low.starts_with(&format!("{}\\", src_low))
                    || dest_low.starts_with(&format!("{}/", src_low)))
            {
                crate::show_tip(
                    "不能把文件夹移动到它自己里面。",
                    "拖进文件夹",
                    self.scale,
                    self.dpi,
                );
                continue;
            }
            let Some(fname) = Path::new(p).file_name().map(|s| s.to_os_string()) else {
                continue;
            };
            let dst = Path::new(&dest_dir).join(&fname);
            let dst_s = dst.to_string_lossy().to_string();
            if dst_s.eq_ignore_ascii_case(p) {
                continue;
            }
            if dst.exists() {
                crate::show_tip(
                    &format!("目标文件夹已存在同名项目：{}", fname.to_string_lossy()),
                    "拖进文件夹",
                    self.scale,
                    self.dpi,
                );
                continue;
            }
            // 用 SHFileOperationW 移动：MoveFileEx 不支持跨盘移动文件夹
            let r = shell_move_path(p, &dst_s);
            if r != 0 {
                crate::log(&format!(
                    "桌面整理: 移入文件夹失败 {} -> {} code={}",
                    p, dst_s, r
                ));
                crate::show_tip(
                    &format!("无法移动到文件夹（错误码 {}）", r),
                    "拖进文件夹",
                    self.scale,
                    self.dpi,
                );
                continue;
            }
            self.forget_path(&src_low);
            moved_any = true;
            crate::log(&format!(
                "桌面整理: 移入文件夹 {} -> {}",
                fname.to_string_lossy(),
                dest_dir
            ));
        }
        if !moved_any {
            return;
        }
        self.persist_unboxed();
        self.persist_dicon_manual();
        self.persist_open_stats();
        self.sync_auto_boxes();
        for i in 0..self.boxes.len() {
            if self.boxes[i].kind == 6 {
                self.sync_mapped_box(i);
            }
        }
        self.persist();
        self.dicon_sig = 0;
        self.refresh_dicons();
        for i in 0..self.boxes.len() {
            self.render_box_cached(i);
        }
    }

    /// 从所有格子和记录中彻底移除某个路径（文件已被移走/移入文件夹时使用）
    fn forget_path(&mut self, low: &str) {
        for b in self.boxes.iter_mut() {
            let before = b.items.len();
            b.items.retain(|it| it.path.to_lowercase() != low);
            b.extra_items.retain(|p| p.to_lowercase() != low);
            b.pin_paths.retain(|p| p.to_lowercase() != low);
            b.multi_sel.retain(|p| p != low);
            if b.items.len() != before {
                b.hover = None;
                b.sel_anchor = None;
                b.sel_flash_until = 0;
                b.drop_target = None;
            }
        }
        self.unboxed.remove(low);
        self.open_stats.remove(low);
        self.dicon_manual.remove(low);
        self.dicon_sel.remove(low);
        if self.drag_path == low {
            self.drag_path.clear();
        }
    }

    /// 把拖动的项目放进另一个格子（不在文件系统移动文件；自动格记作手动固定项）
    unsafe fn drop_items_into_box(&mut self, cb: usize, tb: usize) {
        if cb == tb
            || cb >= self.boxes.len()
            || tb >= self.boxes.len()
            || self.boxes[tb].kind == 6
        {
            return;
        }
        let paths = self.drag_group_paths(cb);
        if paths.is_empty() {
            return;
        }
        let cb_auto = self.boxes[cb].kind != 0 && self.boxes[cb].kind != 6;
        let tb_auto = self.boxes[tb].kind != 0 && self.boxes[tb].kind != 6;
        let mut group_switched = false;
        if self.boxes[tb].kind == 5 {
            if let Some(first) = paths.first() {
                if let Some(g) = combo_group_for_path(first) {
                    if self.boxes[tb].group != g {
                        self.boxes[tb].group = g;
                        self.boxes[tb].tab_anim_init = false;
                        self.boxes[tb].scroll = 0;
                        group_switched = true;
                    }
                }
            }
        }
        let mut moved_lows: HashSet<String> = HashSet::new();
        for p in &paths {
            let low = p.to_lowercase();
            let mut item_opt = None;
            let mut from_box = cb;
            let mut already_in_tb = false;
            for bi2 in 0..self.boxes.len() {
                if let Some(pos) = self.boxes[bi2]
                    .items
                    .iter()
                    .position(|it| it.path.to_lowercase() == low)
                {
                    from_box = bi2;
                    if bi2 == tb {
                        already_in_tb = true;
                    } else {
                        item_opt = Some(self.boxes[bi2].items.remove(pos));
                    }
                    break;
                }
            }
            if already_in_tb {
                continue;
            }
            let Some(item) = item_opt else { continue };
            self.boxes[from_box]
                .extra_items
                .retain(|x| x.to_lowercase() != low);
            if !self.boxes[tb]
                .items
                .iter()
                .any(|it| it.path.to_lowercase() == low)
            {
                self.boxes[tb].items.push(item);
            }
            let from_auto = self.boxes[from_box].kind != 0 && self.boxes[from_box].kind != 6;
            if tb_auto {
                if !self.boxes[tb]
                    .extra_items
                    .iter()
                    .any(|x| x.to_lowercase() == low)
                {
                    self.boxes[tb].extra_items.push(p.clone());
                }
                self.unboxed.insert(low.clone());
            } else if from_auto || cb_auto {
                self.unboxed.insert(low.clone());
            } else {
                self.unboxed.remove(&low);
            }
            moved_lows.insert(low);
        }
        if moved_lows.is_empty() {
            return;
        }
        for b in self.boxes.iter_mut() {
            b.multi_sel.retain(|p| !moved_lows.contains(p));
            b.sel_flash_until = 0;
        }
        self.boxes[tb].multi_sel = moved_lows.iter().cloned().collect();
        self.boxes[tb].sel_flash_until = 0;
        self.persist_unboxed();
        if group_switched {
            self.sync_auto_boxes();
        }
        self.reorder_box(cb);
        self.reorder_box(tb);
        self.boxes[tb].sel_anchor = self.boxes[tb]
            .items
            .iter()
            .position(|it| moved_lows.contains(&it.path.to_lowercase()));
        self.boxes[tb].hover = None;
        let title = self.boxes[tb].title.clone();
        self.persist();
        self.render_box(cb);
        self.render_box(tb);
        crate::log(&format!(
            "桌面整理: 拖入格子「{}」{} 项",
            title,
            moved_lows.len()
        ));
    }

    unsafe fn desktop_drop_point(&self, cur: POINT) -> Option<POINT> {
        let h = WindowFromPoint(cur);
        if h.is_null() {
            return None;
        }
        let root = GetAncestor(h, GA_ROOT);
        let root = if root.is_null() { h } else { root };
        let cls = local_class_name(root);
        if matches!(
            cls.as_str(),
            "Progman" | "WorkerW" | "SysListView32" | "FloatingToolsDeskIcon"
        ) {
            Some(cur)
        } else {
            None
        }
    }

    /// 把格子里的项目拖到桌面：从格子移出，放到拖放位置并磁吸对齐
    unsafe fn unbox_item_to_desktop(&mut self, path_low: &str, drop: POINT) {
        let Some((bi, ii)) = self.item_box_index(path_low) else {
            return;
        };
        // 若被拖项处于多选状态，整组一起拖到桌面
        let targets: Vec<(String, String)> = {
            let b = &self.boxes[bi];
            let sel: HashSet<String> = b.multi_sel.iter().cloned().collect();
            if b.multi_sel.len() > 1 && sel.contains(path_low) {
                b.items
                    .iter()
                    .filter(|it| sel.contains(&it.path.to_lowercase()))
                    .map(|it| (it.path.clone(), it.name.clone()))
                    .collect()
            } else {
                vec![(b.items[ii].path.clone(), b.items[ii].name.clone())]
            }
        };
        let mut placed: Vec<String> = Vec::new();
        for (old_path, name) in targets {
            let on_desktop = {
                let parent = Path::new(&old_path)
                    .parent()
                    .map(|p| p.to_string_lossy().trim_end_matches(['\\', '/']).to_lowercase())
                    .unwrap_or_default();
                Self::desktop_roots_lower().iter().any(|r| *r == parent)
            };
            let mut final_path = old_path.clone();
            if !on_desktop {
                let Some(desk) = desktop_dirs().into_iter().next() else {
                    continue;
                };
                let Some(fname) = Path::new(&old_path).file_name().map(|s| s.to_os_string()) else {
                    continue;
                };
                let dst = desk.join(&fname);
                let dst_s = dst.to_string_lossy().to_string();
                if dst.exists() && !old_path.eq_ignore_ascii_case(&dst_s) {
                    crate::show_tip(
                        "桌面已存在同名项目，无法拖到桌面。",
                        "拖到桌面",
                        self.scale,
                        self.dpi,
                    );
                    continue;
                }
                let r = shell_move_path(&old_path, &dst_s);
                if r != 0 {
                    crate::log(&format!(
                        "桌面整理: 拖到桌面失败 {} -> {} code={}",
                        old_path, dst_s, r
                    ));
                    crate::show_tip(
                        &format!("无法移动到桌面（错误码 {}）", r),
                        "拖到桌面",
                        self.scale,
                        self.dpi,
                    );
                    continue;
                }
                self.apply_item_path_change(&old_path, &dst_s);
                final_path = dst_s;
            }
            let final_low = final_path.to_lowercase();
            for b in self.boxes.iter_mut() {
                let before = b.items.len();
                b.items.retain(|it| it.path.to_lowercase() != final_low);
                b.extra_items.retain(|p| p.to_lowercase() != final_low);
                b.pin_paths.retain(|p| p.to_lowercase() != final_low);
                if b.items.len() != before {
                    b.hover = None;
                    b.multi_sel.retain(|p| p != &final_low);
                }
            }
            self.unboxed.insert(final_low.clone());
            placed.push(final_low);
            crate::log(&format!("桌面整理: 拖到桌面 {}", name));
        }
        if placed.is_empty() {
            return;
        }
        self.persist_unboxed();
        self.reorder_box(bi);
        self.persist();
        self.render_box(bi);
        for i in 0..self.boxes.len() {
            if self.boxes[i].kind == 6 {
                self.sync_mapped_box(i);
            }
        }
        if placed.len() == 1 {
            self.place_dicon_drop(placed[0].clone(), drop.x, drop.y, None);
        } else {
            self.place_dicon_group_drop(&placed, drop.x, drop.y);
        }
        if self.hide_icons {
            crate::show_tip(
                "已开启「隐藏桌面图标」，拖出的项目不会显示在桌面（可在主菜单关闭该选项）。",
                "拖到桌面",
                self.scale,
                self.dpi,
            );
        }
    }

    unsafe fn external_drop_target_at(&self, cur: POINT) -> bool {
        for b in &self.boxes {
            if b.kind != 6 && cur.x >= b.x && cur.x < b.x + b.w && cur.y >= b.y && cur.y < b.y + b.h {
                return false;
            }
        }
        let h = WindowFromPoint(cur);
        if h.is_null() {
            return false;
        }
        let root = GetAncestor(h, GA_ROOT);
        let root = if root.is_null() { h } else { root };
        let mut pid: DWORD = 0;
        GetWindowThreadProcessId(root, &mut pid);
        if pid == GetCurrentProcessId() {
            return false;
        }
        let cls = local_class_name(root);
        !matches!(
            cls.as_str(),
            "Progman"
                | "WorkerW"
                | "Shell_TrayWnd"
                | "Shell_SecondaryTrayWnd"
                | "Windows.UI.Core.CoreWindow"
                | "XamlExplorerHostIslandWindow"
        )
    }

    unsafe fn start_external_drag(&mut self, idx: usize) {
        let drag_low = self.drag_path.clone();
        let Some((bi, _ii)) = self.item_box_index(&drag_low) else {
            self.boxes[idx].drag_mode = 0;
            self.drag_path.clear();
            self.hide_drag_ghost();
            self.clear_drop_highlights();
            ReleaseCapture();
            return;
        };
        let multi = self.boxes[bi]
            .multi_sel
            .iter()
            .any(|p| p == &drag_low);
        let selected: HashSet<String> = if multi {
            self.boxes[bi].multi_sel.iter().cloned().collect()
        } else {
            let mut set = HashSet::new();
            set.insert(drag_low.clone());
            set
        };
        let paths: Vec<String> = self.boxes[bi]
            .items
            .iter()
            .filter(|it| selected.contains(&it.path.to_lowercase()))
            .map(|it| it.path.clone())
            .collect();
        if paths.is_empty() {
            self.boxes[idx].drag_mode = 0;
            self.drag_path.clear();
            self.hide_drag_ghost();
            self.clear_drop_highlights();
            ReleaseCapture();
            return;
        }
        self.boxes[idx].drag_mode = 0;
        self.drag_path.clear();
        self.hide_drag_ghost();
        for b in self.boxes.iter_mut() {
            b.hover = None;
            b.drop_target = None;
            b.drop_box_hover = false;
        }
        let ole_hr = OleInitialize(null_mut());
        let mut effect: u32 = 3;
        let hr = drag_drop_paths(&paths, &mut effect);
        if ole_hr >= 0 {
            OleUninitialize();
        }
        ReleaseCapture();
        crate::log(&format!(
            "桌面整理: 拖出 {} 项，hr=0x{:08X} effect={}",
            paths.len(),
            hr as u32,
            effect
        ));
        if (effect & 2) != 0 {
            self.prune_moved_paths(&paths);
        }
        for i in 0..self.boxes.len() {
            self.render_box_cached(i);
        }
    }

    unsafe fn prune_moved_paths(&mut self, paths: &[String]) {
        let gone: HashSet<String> = paths
            .iter()
            .filter(|p| !Path::new(p).exists())
            .map(|p| p.to_lowercase())
            .collect();
        if gone.is_empty() {
            return;
        }
        let mut changed: Vec<usize> = Vec::new();
        for (bi, b) in self.boxes.iter_mut().enumerate() {
            let before = b.items.len();
            b.items.retain(|it| !gone.contains(&it.path.to_lowercase()));
            b.multi_sel.retain(|p| !gone.contains(p));
            b.extra_items.retain(|p| !gone.contains(&p.to_lowercase()));
            b.pin_paths.retain(|p| !gone.contains(&p.to_lowercase()));
            if b.items.len() != before {
                b.hover = None;
                b.scroll = 0;
                changed.push(bi);
            }
        }
        let any_changed = !changed.is_empty();
        for bi in changed {
            self.reorder_box(bi);
            self.render_box(bi);
        }
        if any_changed {
            self.persist();
        }
    }

    unsafe fn delete_selected_recycle(&mut self, idx: usize) {
        if idx >= self.boxes.len() || self.boxes[idx].kind == 6 {
            return;
        }
        let sel: HashSet<String> = self.boxes[idx].multi_sel.iter().cloned().collect();
        let targets: Vec<(String, String)> = self.boxes[idx]
            .items
            .iter()
            .filter(|it| sel.contains(&it.path.to_lowercase()))
            .map(|it| (it.path.clone(), it.name.clone()))
            .collect();
        if targets.is_empty() {
            return;
        }
        let mut from: Vec<u16> = Vec::new();
        for (path, _) in &targets {
            from.extend(path.encode_utf16());
            from.push(0);
        }
        from.push(0);
        let mut fop: SHFILEOPSTRUCTW = zeroed();
        fop.hwnd = self.boxes[idx].hwnd;
        fop.wFunc = FO_DELETE;
        fop.pFrom = from.as_ptr();
        fop.fFlags = FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_SILENT | FOF_NOERRORUI;
        let r = SHFileOperationW(&mut fop);
        let deleted: HashSet<String> = targets
            .iter()
            .filter(|(p, _)| !Path::new(p).exists())
            .map(|(p, _)| p.to_lowercase())
            .collect();
        if !deleted.is_empty() {
            self.boxes[idx]
                .items
                .retain(|it| !deleted.contains(&it.path.to_lowercase()));
            self.boxes[idx].multi_sel.retain(|p| !deleted.contains(p));
            self.boxes[idx].sel_anchor = None;
            self.boxes[idx].sel_flash_until = 0;
            self.boxes[idx].hover = None;
            self.reorder_box(idx);
            self.persist();
            self.render_box(idx);
            crate::log(&format!("桌面整理: 删除到回收站 {} 项，r={}", deleted.len(), r));
        } else if r != 0 {
            crate::log(&format!("桌面整理: 删除到回收站失败 r={}", r));
        }
    }

    unsafe fn open_item_in_box(&mut self, idx: usize, item: usize) {
        let Some((path, kind)) = self
            .boxes
            .get(idx)
            .and_then(|b| b.items.get(item).map(|it| (it.path.clone(), b.kind)))
        else {
            return;
        };
        let hwnd = self.boxes[idx].hwnd;
        if Path::new(&path).is_dir() {
            self.note_opened(&path);
            if kind == 6 {
                self.boxes[idx].map_sub = path;
                self.sync_mapped_box(idx);
                self.reorder_box(idx);
                self.persist();
                self.render_box(idx);
            } else {
                if matches!(self.boxes[idx].sort_mode, 4 | 5) {
                    self.reorder_box(idx);
                    self.persist();
                    self.render_box(idx);
                }
                self.enter_box_folder(idx, &path);
            }
            return;
        }
        self.note_opened(&path);
        if matches!(self.boxes[idx].sort_mode, 4 | 5) {
            self.reorder_box(idx);
            self.persist();
            self.render_box(idx);
        }
        open_path(hwnd, &path);
    }

    unsafe fn on_key_down(&mut self, idx: usize, vk: i32) {
        if idx >= self.boxes.len() {
            return;
        }
        if vk == 0x08 && self.map_back_rect(idx).is_some() {
            self.map_go_up(idx);
            return;
        }
        let ctrl = (GetAsyncKeyState(VK_CONTROL) as u16 & 0x8000) != 0;
        let shift = (GetAsyncKeyState(VK_SHIFT) as u16 & 0x8000) != 0;
        let n = self.boxes[idx].items.len();
        if n == 0 {
            return;
        }
        if ctrl && vk == VK_A {
            let all: Vec<String> = self.boxes[idx]
                .items
                .iter()
                .map(|it| it.path.to_lowercase())
                .collect();
            self.boxes[idx].multi_sel = all;
            self.boxes[idx].sel_anchor = Some(0);
            self.boxes[idx].sel_flash_until = 0;
            self.render_box(idx);
            return;
        }
        if vk == VK_ESCAPE as i32 {
            if self.boxes[idx].drag_mode == 6 {
                self.cancel_box_marquee(idx);
                return;
            }
            self.boxes[idx].multi_sel.clear();
            self.boxes[idx].sel_anchor = None;
            self.boxes[idx].sel_flash_until = 0;
            self.render_box(idx);
            return;
        }
        if vk == VK_DELETE {
            self.delete_selected_recycle(idx);
            return;
        }
        if vk == 0x71 {
            let mut target = self.boxes[idx].sel_anchor;
            if target.is_none() {
                if let Some(p) = self.boxes[idx].multi_sel.first() {
                    target = self.boxes[idx]
                        .items
                        .iter()
                        .position(|it| it.path.to_lowercase() == *p);
                }
            }
            if let Some(t) = target {
                if t < n {
                    self.begin_item_rename(idx, t);
                }
            }
            return;
        }
        if vk == VK_RETURN as i32 {
            let sel: HashSet<String> = self.boxes[idx].multi_sel.iter().cloned().collect();
            let targets: Vec<usize> = self.boxes[idx]
                .items
                .iter()
                .enumerate()
                .filter(|(_, it)| sel.contains(&it.path.to_lowercase()))
                .map(|(i, _)| i)
                .collect();
            if let Some(&first) = targets.first() {
                self.open_item_in_box(idx, first);
                for &t in targets.iter().skip(1) {
                    let path = self.boxes[idx].items[t].path.clone();
                    self.note_opened(&path);
                    open_path(self.boxes[idx].hwnd, &path);
                }
            } else if let Some(a) = self.boxes[idx].sel_anchor {
                if a < n {
                    self.open_item_in_box(idx, a);
                }
            }
            return;
        }
        if matches!(vk, VK_LEFT | VK_RIGHT | VK_UP | VK_DOWN) {
            let (_, _, _, _, _, cols_i, max_scroll) = self.layout_metrics(
                self.boxes[idx].w,
                self.boxes[idx].h,
                &self.boxes[idx].items,
                self.boxes[idx].icon_size,
                self.boxes[idx].kind,
            );
            let cols = cols_i.max(1) as usize;
            let cur = self.boxes[idx].sel_anchor.unwrap_or(0).min(n - 1);
            let target = match vk {
                VK_LEFT => {
                    if cur % cols > 0 { cur - 1 } else { cur }
                }
                VK_RIGHT => {
                    if cur % cols + 1 < cols && cur + 1 < n { cur + 1 } else { cur }
                }
                VK_UP => {
                    if cur >= cols { cur - cols } else { cur }
                }
                VK_DOWN => {
                    if cur + cols < n { cur + cols } else { cur }
                }
                _ => cur,
            };
            if shift {
                let a = self.boxes[idx].sel_anchor.unwrap_or(cur);
                let (lo, hi) = if a <= target { (a, target) } else { (target, a) };
                let sel: Vec<String> = (lo..=hi)
                    .filter_map(|k| self.boxes[idx].items.get(k).map(|it| it.path.to_lowercase()))
                    .collect();
                self.boxes[idx].multi_sel = sel;
                self.boxes[idx].sel_anchor = Some(a);
            } else {
                let low = self.boxes[idx].items[target].path.to_lowercase();
                self.boxes[idx].multi_sel = vec![low];
                self.boxes[idx].sel_anchor = Some(target);
            }
            self.boxes[idx].sel_flash_until = 0;
            let title_h = self.px(TITLE_H_DIP);
            let tab_h = self.tab_bar_h(self.boxes[idx].kind);
            let (_, cell_h_dip) = cell_dip_for_size(self.boxes[idx].icon_size);
            let cell_h = self.px(cell_h_dip);
            let view_top = title_h + tab_h + self.px(4.0);
            let view_bottom = self.boxes[idx].h - self.px(10.0);
            let row = (target / cols) as i32;
            let cell_y = view_top + row * cell_h - self.boxes[idx].scroll;
            let old_scroll = self.boxes[idx].scroll;
            if cell_y < view_top {
                self.boxes[idx].scroll = (self.boxes[idx].scroll - (view_top - cell_y)).max(0);
            } else if cell_y + cell_h > view_bottom {
                self.boxes[idx].scroll =
                    (self.boxes[idx].scroll + (cell_y + cell_h - view_bottom)).min(max_scroll);
            }
            if self.boxes[idx].scroll != old_scroll {
                self.boxes[idx].scroll_show_until = GetTickCount64() + 1500;
            }
            self.render_box_cached(idx);
        }
    }

    unsafe fn on_item_drag_move_at(&mut self, idx: usize, cur: POINT) {
        self.update_drag_ghost_pos();
        if self.external_drop_target_at(cur) {
            self.start_external_drag(idx);
            return;
        }
        self.handle_item_drag_move(cur);
    }

    unsafe fn on_mouse_move(&mut self, idx: usize) {
        let hwnd = self.boxes[idx].hwnd;
        let mut cur = POINT::default();
        GetCursorPos(&mut cur);
        if self.boxes[idx].drag_mode == 1 {
            let nx = cur.x - self.boxes[idx].drag_off.0;
            let ny = cur.y - self.boxes[idx].drag_off.1;
            let w = self.boxes[idx].w;
            let h = self.boxes[idx].h;
            let (sx, sy) = self.snap_move(idx, nx, ny, w, h);
            self.boxes[idx].x = sx;
            self.boxes[idx].y = sy;
            self.boxes[idx].glass.move_layered(sx, sy);
            return;
        }
        if self.boxes[idx].drag_mode == 2 {
            let dx = cur.x - self.boxes[idx].resize_cursor.0;
            let dy = cur.y - self.boxes[idx].resize_cursor.1;
            let nw_raw = (self.boxes[idx].resize_size.0 + dx).max(self.px(MIN_W_DIP));
            let snap_px = self.snap();
            let mut width_match: Option<i32> = None;
            for (j, o) in self.boxes.iter().enumerate() {
                if j == idx || o.w < self.px(MIN_W_DIP) {
                    continue;
                }
                let d = (o.w - nw_raw).abs();
                if d <= snap_px && width_match.map_or(true, |w| d < (w - nw_raw).abs()) {
                    width_match = Some(o.w);
                }
            }
            let nw = match width_match {
                Some(ow) => ow,
                None => self.snap_width_columns(idx, nw_raw),
            };
            let nh_raw = (self.boxes[idx].resize_size.1 + dy).max(self.px(MIN_H_DIP));
            let nh = self.snap_height_rows(idx, nh_raw);
            let x = self.boxes[idx].x;
            let y = self.boxes[idx].y;
            let (mut sw, sh) = self.snap_resize(idx, x, y, nw, nh);
            if let Some(ow) = width_match {
                sw = ow;
            }
            let hw = self.boxes[idx].hwnd;
            self.boxes[idx].w = sw;
            self.boxes[idx].h = sh;
            SetWindowPos(
                hw,
                null_mut(),
                0,
                0,
                sw,
                sh,
                SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE,
            );
            self.boxes[idx].tab_anim_init = false;
            self.render_box(idx);
            return;
        }
        if self.boxes[idx].drag_mode == 4 {
            let elapsed = GetTickCount64().saturating_sub(self.boxes[idx].drag_start_ms);
            if elapsed >= 300 {
                self.tick_tab_anim(idx);
            }
            return;
        }
        // hover tracking
        let mut pt = cur;
        ScreenToClient(hwnd, &mut pt);
        let item = self.hit_item(idx, pt.x, pt.y);
        let rz = self.px(RESIZE_DIP);
        let grip = !self.boxes[idx].locked
            && pt.x >= self.boxes[idx].w - rz
            && pt.y >= self.boxes[idx].h - rz;
        if self.boxes[idx].hover != item || self.boxes[idx].grip_hover != grip {
            self.boxes[idx].hover = item;
            self.boxes[idx].grip_hover = grip;
            self.render_box_cached(idx);
        }
        let mut tme = TRACKMOUSEEVENT {
            cbSize: size_of::<TRACKMOUSEEVENT>() as DWORD,
            dwFlags: TME_LEAVE,
            hwndTrack: hwnd,
            dwHoverTime: 0,
        };
        TrackMouseEvent(&mut tme);
        let back_hover = self
            .map_back_rect(idx)
            .map(|(x1, y1, x2, y2)| pt.x >= x1 && pt.x <= x2 && pt.y >= y1 && pt.y <= y2)
            .unwrap_or(false);
        if self.boxes[idx].drag_mode == 0 {
            SetCursor(if grip {
                self.cur_diag
            } else if back_hover || item.is_some() {
                self.cur_hand
            } else {
                self.cur_arrow
            });
        }
    }

    unsafe fn on_lbuttondown(&mut self, idx: usize, lparam: LPARAM) {
        let lx = (lparam & 0xFFFF) as i16 as i32;
        let ly = ((lparam >> 16) & 0xFFFF) as i16 as i32;
        if let Some((bx1, by1, bx2, by2)) = self.map_back_rect(idx) {
            if lx >= bx1 && lx <= bx2 && ly >= by1 && ly <= by2 {
                self.map_go_up(idx);
                return;
            }
        }
        if self.boxes[idx].kind == 5 {
            let title_h = self.px(TITLE_H_DIP);
            let tab_h = self.tab_bar_h(5);
            if ly >= title_h && ly < title_h + tab_h {
                let rects = self.tab_anim_rects(&self.boxes[idx]);
                for g in 0..3usize {
                    let (tx, tx2) = rects[g];
                    if lx >= tx && lx < tx2 {
                        let p = self.boxes[idx]
                            .tab_order
                            .iter()
                            .position(|&v| v == g as u8)
                            .unwrap_or(0);
                        let hwnd = self.boxes[idx].hwnd;
                        self.boxes[idx].drag_mode = 4;
                        self.boxes[idx].drag_from = p;
                        self.boxes[idx].drag_start_ms = GetTickCount64();
                        self.boxes[idx].tab_anim_last_ms = GetTickCount64();
                        self.boxes[idx].tab_dragging = false;
                        self.boxes[idx].tab_drag_group = g as u8;
                        self.boxes[idx].tab_drag_grab = lx - tx;
                        SetTimer(hwnd, TAB_ANIM_TIMER, 16, null());
                        SetCapture(hwnd);
                        return;
                    }
                }
                return;
            }
        }
        let locked = self.boxes[idx].locked;
        let hwnd = self.boxes[idx].hwnd;
        SetFocus(hwnd);
        let w = self.boxes[idx].w;
        let h = self.boxes[idx].h;
        let resize_zone = self.px(RESIZE_DIP);
        let mut cur = POINT::default();
        GetCursorPos(&mut cur);
        if !locked && lx >= w - resize_zone && ly >= h - resize_zone {
            self.boxes[idx].drag_mode = 2;
            self.boxes[idx].resize_cursor = (cur.x, cur.y);
            self.boxes[idx].resize_size = (w, h);
            SetCapture(hwnd);
            return;
        }
        if let Some(item) = self.hit_item(idx, lx, ly) {
            let ctrl = (GetAsyncKeyState(VK_CONTROL) as u16 & 0x8000) != 0;
            let shift = (GetAsyncKeyState(VK_SHIFT) as u16 & 0x8000) != 0;
            let Some(low) = self.boxes[idx].items.get(item).map(|it| it.path.to_lowercase()) else {
                return;
            };
            if ctrl {
                if let Some(pos) = self.boxes[idx].multi_sel.iter().position(|p| p == &low) {
                    self.boxes[idx].multi_sel.remove(pos);
                } else {
                    self.boxes[idx].multi_sel.push(low);
                }
                self.boxes[idx].sel_anchor = Some(item);
                self.boxes[idx].sel_flash_until = 0;
                self.render_box(idx);
                return;
            }
            if shift {
                let a = self.boxes[idx].sel_anchor.unwrap_or(item);
                let (lo, hi) = if a <= item { (a, item) } else { (item, a) };
                let sel: Vec<String> = (lo..=hi)
                    .filter_map(|k| self.boxes[idx].items.get(k).map(|it| it.path.to_lowercase()))
                    .collect();
                self.boxes[idx].multi_sel = sel;
                self.boxes[idx].sel_anchor = Some(a);
                self.boxes[idx].sel_flash_until = 0;
                self.render_box(idx);
                return;
            }
            let already = self.boxes[idx].multi_sel.iter().any(|p| p == &low);
            if !already {
                self.boxes[idx].multi_sel = vec![low];
                self.boxes[idx].sel_anchor = Some(item);
            } else if self.boxes[idx].multi_sel.len() == 1 {
                self.boxes[idx].sel_anchor = Some(item);
            }
            self.boxes[idx].sel_flash_until = if already && self.boxes[idx].multi_sel.len() > 1 {
                0
            } else {
                GetTickCount64() + SEL_FLASH_MS
            };
            self.boxes[idx].drag_mode = 5;
            self.boxes[idx].drag_from = item;
            self.boxes[idx].drag_off = (lx, ly);
            SetCapture(hwnd);
            self.render_box(idx);
            return;
        }
        let (title_h, _, _, _, _, _, _) = self.layout_metrics(
            w,
            h,
            &self.boxes[idx].items,
            self.boxes[idx].icon_size,
            self.boxes[idx].kind,
        );
        let view_top = title_h + self.tab_bar_h(self.boxes[idx].kind) + self.px(4.0);
        let view_bottom = h - self.px(10.0);
        if ly >= view_top && ly < view_bottom {
            let ctrl = (GetAsyncKeyState(VK_CONTROL) as u16 & 0x8000) != 0;
            let base = if ctrl {
                self.boxes[idx].multi_sel.clone()
            } else {
                Vec::new()
            };
            self.boxes[idx].marquee = Some(BoxMarquee {
                anchor: (lx, ly),
                moved: false,
                add: ctrl,
                base,
            });
            self.boxes[idx].sel_flash_until = 0;
            self.boxes[idx].drag_mode = 6;
            SetCapture(hwnd);
            return;
        }
        if !self.boxes[idx].multi_sel.is_empty() || self.boxes[idx].sel_anchor.is_some() {
            self.boxes[idx].multi_sel.clear();
            self.boxes[idx].sel_anchor = None;
            self.boxes[idx].sel_flash_until = 0;
            self.render_box(idx);
        }
        if locked {
            return;
        }
        self.boxes[idx].drag_mode = 1;
        self.boxes[idx].drag_off = (cur.x - self.boxes[idx].x, cur.y - self.boxes[idx].y);
        SetCapture(hwnd);
    }

    unsafe fn on_lbuttonup(&mut self, idx: usize, _lparam: LPARAM) {
        if self.boxes[idx].drag_mode == 0 {
            return;
        }
        let mode = self.boxes[idx].drag_mode;
        let tab_from = self.boxes[idx].drag_from;
        let tab_ms = self.boxes[idx].drag_start_ms;
        self.boxes[idx].drag_mode = 0;
        ReleaseCapture();
        if mode == 6 {
            let mq = self.boxes[idx].marquee.take();
            self.hide_marquee_window();
            let mut keep_sel = false;
            if let Some(mq) = mq {
                if mq.moved {
                    keep_sel = true;
                    let first = self.boxes[idx].multi_sel.first().cloned();
                    self.boxes[idx].sel_anchor = first.and_then(|p| {
                        self.boxes[idx]
                            .items
                            .iter()
                            .position(|it| it.path.to_lowercase() == p)
                    });
                    crate::log(&format!(
                        "桌面整理: 格子框选 {} 项",
                        self.boxes[idx].multi_sel.len()
                    ));
                } else if !mq.add {
                    self.boxes[idx].multi_sel.clear();
                    self.boxes[idx].sel_anchor = None;
                }
            }
            // 框选多选保持可见，直到用户点击空白/执行操作；不自动清除
            self.boxes[idx].sel_flash_until = 0;
            self.render_box_cached(idx);
            return;
        }
        if mode == 3 {
            let low = self.drag_path.clone();
            let group = self.drag_group_paths(idx);
            let mut cur = POINT::default();
            GetCursorPos(&mut cur);
            if !low.is_empty() && !group.is_empty() {
                if let Some((_fb, _fi, dir)) = self.folder_drop_target_at(cur) {
                    self.move_group_into_folder(&group, &dir);
                } else if let Some(tb) = self.any_box_at_point(cur) {
                    if self.boxes[tb].kind == 6 {
                        let dir = self.mapped_box_dir(tb);
                        if !dir.is_empty() {
                            self.move_group_into_folder(&group, &dir);
                        }
                    } else if let Some(dir) = self.boxes[tb].browse.as_ref().map(|br| br.cur.clone())
                    {
                        self.move_group_into_folder(&group, &dir);
                    } else if tb != idx {
                        self.drop_items_into_box(idx, tb);
                    }
                } else if let Some(pt) = self.desktop_drop_point(cur) {
                    self.unbox_item_to_desktop(&low, pt);
                }
            }
            self.drag_path.clear();
            self.hide_drag_ghost();
            let mut touched: Vec<usize> = Vec::new();
            for (bi, b) in self.boxes.iter_mut().enumerate() {
                if b.hover.is_some() || b.drop_target.is_some() || b.drop_box_hover {
                    b.hover = None;
                    b.drop_target = None;
                    b.drop_box_hover = false;
                    touched.push(bi);
                }
            }
            self.persist();
            for bi in touched {
                self.render_box_cached(bi);
            }
            return;
        }
        if mode == 5 {
            return;
        }
        self.persist();
        if mode == 1 {
            self.render_box(idx);
        }
        if mode == 4 {
            let hwnd = self.boxes[idx].hwnd;
            self.boxes[idx].tab_dragging = false;
            if GetTickCount64().saturating_sub(tab_ms) < 300 {
                KillTimer(hwnd, TAB_ANIM_TIMER);
                let gi = self.boxes[idx].tab_order[tab_from.min(2)];
                self.set_box_group(idx, gi);
            } else {
                self.persist();
                self.boxes[idx].tab_anim_last_ms = GetTickCount64();
                self.tick_tab_anim(idx);
            }
        }
    }

    unsafe fn on_lbutton_dblclk(&mut self, idx: usize, lparam: LPARAM) {
        let hwnd = self.boxes[idx].hwnd;
        let lx = (lparam & 0xFFFF) as i16 as i32;
        let ly = ((lparam >> 16) & 0xFFFF) as i16 as i32;
        if let Some(item) = self.hit_item(idx, lx, ly) {
            self.boxes[idx].sel_flash_until = GetTickCount64() + SEL_FLASH_MS;
            self.open_item_in_box(idx, item);
            return;
        }
        let title_h = self.px(TITLE_H_DIP);
        if ly < title_h {
            self.begin_rename(idx);
        }
    }

    unsafe fn on_mousewheel(&mut self, idx: usize, wparam: WPARAM) {
        let delta = (((wparam >> 16) & 0xFFFF) as i16 as i32) / 120;
        let w = self.boxes[idx].w;
        let h = self.boxes[idx].h;
        let (_, _, _, _, _, _, max_scroll) = self.layout_metrics(
            w,
            h,
            &self.boxes[idx].items,
            self.boxes[idx].icon_size,
            self.boxes[idx].kind,
        );
        if max_scroll <= 0 {
            return;
        }
        let (_, cell_h_dip) = cell_dip_for_size(self.boxes[idx].icon_size);
        let step = self.px(cell_h_dip);
        let old = self.boxes[idx].scroll;
        let new_scroll = (old - delta * step).clamp(0, max_scroll);
        self.boxes[idx].scroll = new_scroll;
        if new_scroll != old {
            self.boxes[idx].scroll_show_until = GetTickCount64() + 1500;
        }
        self.render_box_cached(idx);
    }

    unsafe fn on_dropfiles(&mut self, idx: usize, hdrop: HANDLE) {
        let count = DragQueryFileW(hdrop, u32::MAX, null_mut(), 0);
        let mut paths = Vec::new();
        for i in 0..count {
            let n = DragQueryFileW(hdrop, i, null_mut(), 0);
            if n == 0 {
                continue;
            }
            let mut buf = vec![0u16; n as usize + 1];
            let m = DragQueryFileW(hdrop, i, buf.as_mut_ptr(), buf.len() as u32);
            if m > 0 {
                paths.push(String::from_utf16_lossy(&buf[..m as usize]));
            }
        }
        DragFinish(hdrop);
        self.add_paths(idx, paths);
    }

    unsafe fn on_setcursor(&mut self, idx: usize) -> LRESULT {
        let hwnd = self.boxes[idx].hwnd;
        let mut pt = POINT::default();
        GetCursorPos(&mut pt);
        ScreenToClient(hwnd, &mut pt);
        let w = self.boxes[idx].w;
        let h = self.boxes[idx].h;
        let rz = self.px(RESIZE_DIP);
        let back_hover = self
            .map_back_rect(idx)
            .map(|(x1, y1, x2, y2)| pt.x >= x1 && pt.x <= x2 && pt.y >= y1 && pt.y <= y2)
            .unwrap_or(false);
        let grip = !self.boxes[idx].locked && pt.x >= w - rz && pt.y >= h - rz;
        if self.boxes[idx].grip_hover != grip {
            self.boxes[idx].grip_hover = grip;
            self.render_box_cached(idx);
        }
        if self.boxes[idx].drag_mode == 1 {
            SetCursor(self.cur_move);
        } else if self.boxes[idx].drag_mode == 6 {
            SetCursor(self.cur_arrow);
        } else if self.boxes[idx].drag_mode == 2 || grip {
            SetCursor(self.cur_diag);
        } else if back_hover || self.hit_item(idx, pt.x, pt.y).is_some() {
            SetCursor(self.cur_hand);
        } else {
            SetCursor(self.cur_arrow);
        }
        1
    }
}

unsafe extern "system" fn edit_wndproc(
    hwnd: HWND,
    msg: UINT,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let ptr = MANAGER.load(Ordering::Relaxed);
    if !ptr.is_null() {
        let mgr = &mut *ptr;
        if let Some(e) = mgr.edit.as_ref() {
            if e.hwnd == hwnd {
                if msg == WM_KEYDOWN {
                    if wparam as u32 == VK_RETURN {
                        mgr.finish_rename(true);
                        return 0;
                    }
                    if wparam as u32 == VK_ESCAPE {
                        mgr.finish_rename(false);
                        return 0;
                    }
                }
                let old = e.old_proc;
                if msg == WM_KILLFOCUS {
                    let _ = CallWindowProcW(old, hwnd, msg, wparam, lparam);
                    mgr.finish_rename(true);
                    return 0;
                }
                return CallWindowProcW(old, hwnd, msg, wparam, lparam);
            }
        }
    }
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

unsafe extern "system" fn box_wndproc(
    hwnd: HWND,
    msg: UINT,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let ptr = MANAGER.load(Ordering::Relaxed);
    if ptr.is_null() {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    let mgr = &mut *ptr;
    if msg == 0x0081 {
        return 1;
    }
    let idx = mgr.boxes.iter().position(|b| b.hwnd == hwnd);
    match msg {
        0x0084 => 1,
        WM_WINDOWPOSCHANGING => {
            force_window_pos_bottom(lparam);
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_MOUSEACTIVATE => {
            // 左键点击允许激活：否则桌面系统右键菜单（Win11 XAML/弹出菜单）在点击盒子空白处时收不回去
            let mouse_msg = ((lparam >> 16) & 0xFFFF) as u32;
            if mouse_msg == WM_LBUTTONDOWN || mouse_msg == WM_LBUTTONDBLCLK {
                1 // MA_ACTIVATE
            } else {
                MA_NOACTIVATE
            }
        }
        WM_ACTIVATE => {
            // 激活后立即压回最底层，保持贴在桌面层、不盖住普通窗口
            if (wparam & 0xFFFF) as u32 != 0 {
                SetWindowPos(
                    hwnd,
                    HWND_BOTTOM,
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                );
            }
            0
        }
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = zeroed();
            let hdc = BeginPaint(hwnd, &mut ps);
            if !hdc.is_null() {
                EndPaint(hwnd, &ps);
            }
            0
        }
        WM_LBUTTONDOWN => {
            if let Some(i) = idx {
                mgr.on_lbuttondown(i, lparam);
            }
            0
        }
        WM_LBUTTONUP => {
            if let Some(i) = idx {
                mgr.on_lbuttonup(i, lparam);
            }
            0
        }
        WM_LBUTTONDBLCLK => {
            if let Some(i) = idx {
                mgr.on_lbutton_dblclk(i, lparam);
            }
            0
        }
        WM_MOUSEMOVE => {
            if let Some(i) = idx {
                let mx = (lparam & 0xFFFF) as i16 as i32;
                let my = ((lparam >> 16) & 0xFFFF) as i16 as i32;
                match mgr.boxes[i].drag_mode {
                    6 => mgr.update_box_marquee(i, mx, my),
                    5 => {
                        let (dx, dy) =
                            (mx - mgr.boxes[i].drag_off.0, my - mgr.boxes[i].drag_off.1);
                        if dx.abs() > mgr.px(5.0) || dy.abs() > mgr.px(5.0) {
                            let ii = mgr.boxes[i].drag_from;
                            let path_low = mgr.boxes[i]
                                .items
                                .get(ii)
                                .map(|it| it.path.to_lowercase());
                            if let Some(low) = path_low {
                                mgr.drag_path = low;
                                mgr.boxes[i].drag_mode = 3;
                                mgr.boxes[i].hover = None;
                                let count = mgr.drag_group_paths(i).len();
                                let primary = mgr.boxes[i]
                                    .items
                                    .iter()
                                    .position(|it| it.path.to_lowercase() == mgr.drag_path)
                                    .unwrap_or(ii);
                                mgr.show_drag_ghost(i, primary, count);
                                let sp = POINT {
                                    x: mgr.boxes[i].x + mx,
                                    y: mgr.boxes[i].y + my,
                                };
                                mgr.on_item_drag_move_at(i, sp);
                            } else {
                                mgr.boxes[i].drag_mode = 0;
                                ReleaseCapture();
                            }
                        }
                    }
                    3 => {
                        let sp = POINT {
                            x: mgr.boxes[i].x + mx,
                            y: mgr.boxes[i].y + my,
                        };
                        mgr.on_item_drag_move_at(i, sp);
                    }
                    _ => mgr.on_mouse_move(i),
                }
            }
            0
        }
        WM_MOUSEWHEEL => {
            if let Some(i) = idx {
                mgr.on_mousewheel(i, wparam);
            }
            0
        }
        WM_SETCURSOR => {
            if let Some(i) = idx {
                mgr.on_setcursor(i)
            } else {
                DefWindowProcW(hwnd, msg, wparam, lparam)
            }
        }
        WM_RBUTTONUP => {
            if let Some(i) = idx {
                if mgr.boxes[i].drag_mode == 6 {
                    mgr.cancel_box_marquee(i);
                    return 0;
                }
                let lx = (lparam & 0xFFFF) as i16 as i32;
                let ly = ((lparam >> 16) & 0xFFFF) as i16 as i32;
                let item = mgr.hit_item(i, lx, ly);
                if let Some(ii) = item {
                    if let Some(low) = mgr.boxes[i].items.get(ii).map(|it| it.path.to_lowercase()) {
                        if !mgr.boxes[i].multi_sel.contains(&low) {
                            mgr.boxes[i].multi_sel = vec![low];
                            mgr.boxes[i].sel_anchor = Some(ii);
                            mgr.boxes[i].sel_flash_until = GetTickCount64() + SEL_FLASH_MS;
                        } else {
                            mgr.boxes[i].sel_flash_until = 0;
                        }
                        mgr.render_box_cached(i);
                    }
                }
                show_box_menu(hwnd, Some(i), item);
            }
            0
        }
        WM_DROPFILES => {
            if let Some(i) = idx {
                mgr.on_dropfiles(i, wparam as HANDLE);
            }
            0
        }
        WM_MOUSELEAVE => {
            if let Some(i) = idx {
                if mgr.boxes[i].drag_mode == 0
                    && (mgr.boxes[i].hover.is_some() || mgr.boxes[i].grip_hover)
                {
                    mgr.boxes[i].hover = None;
                    mgr.boxes[i].grip_hover = false;
                    mgr.render_box_cached(i);
                }
            }
            0
        }
        WM_CAPTURECHANGED => {
            if let Some(i) = idx {
                let mode = mgr.boxes[i].drag_mode;
                mgr.boxes[i].drag_mode = 0;
                if mode == 6 {
                    if let Some(mq) = mgr.boxes[i].marquee.take() {
                        mgr.hide_marquee_window();
                        mgr.boxes[i].multi_sel = mq.base;
                        mgr.boxes[i].sel_anchor = None;
                    }
                    mgr.render_box_cached(i);
                } else if mode == 3 {
                    mgr.drag_path.clear();
                    mgr.hide_drag_ghost();
                    mgr.clear_drop_highlights();
                } else if mode == 4 {
                    mgr.boxes[i].tab_dragging = false;
                    mgr.persist();
                    mgr.boxes[i].tab_anim_last_ms = GetTickCount64();
                    mgr.tick_tab_anim(i);
                }
            }
            0
        }
        WM_TIMER => {
            let tid = wparam as usize;
            if tid == TAB_ANIM_TIMER {
                if let Some(i) = idx {
                    mgr.tick_tab_anim(i);
                }
                0
            } else if tid == RENAME_TIMER_BOX {
                KillTimer(hwnd, RENAME_TIMER_BOX);
                if let Some(i) = idx {
                    mgr.begin_rename(i);
                }
                0
            } else if tid >= RENAME_TIMER_ITEM_BASE {
                KillTimer(hwnd, tid);
                if let Some(i) = idx {
                    mgr.begin_item_rename(i, tid - RENAME_TIMER_ITEM_BASE);
                }
                0
            } else {
                DefWindowProcW(hwnd, msg, wparam, lparam)
            }
        }
        WM_KEYDOWN => {
            if let Some(i) = idx {
                mgr.on_key_down(i, wparam as i32);
            }
            0
        }
        WM_SIZE => 0,
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

unsafe extern "system" fn dicon_wndproc(
    hwnd: HWND,
    msg: UINT,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let Some(m) = mgr() else {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    };
    let idx = m.dicon_wins.iter().position(|d| d.hwnd == hwnd);
    match msg {
        WM_LBUTTONDOWN => {
            if let Some(i) = idx {
                let mut cur = POINT::default();
                GetCursorPos(&mut cur);
                let cell = {
                    let w = &m.dicon_wins[i];
                    m.dicon_cell_at(w.x + w.w / 2, w.y + w.h / 2)
                };
                let path_low = m.dicon_wins[i].path.to_lowercase();
                m.dicon_drag_group.clear();
                if m.dicon_sel.len() > 1 && m.dicon_sel.contains(&path_low) {
                    let group: Vec<(usize, i32, i32)> = m
                        .dicon_wins
                        .iter()
                        .enumerate()
                        .filter(|(_, w)| m.dicon_sel.contains(&w.path.to_lowercase()))
                        .map(|(j, w)| (j, cur.x - w.x, cur.y - w.y))
                        .collect();
                    m.dicon_drag_group = group;
                }
                let w = &mut m.dicon_wins[i];
                w.drag_off = (cur.x - w.x, cur.y - w.y);
                w.drag_from = (w.x, w.y);
                w.drag_cell = cell;
                w.drag = true;
                w.moved = false;
                SetCapture(hwnd);
            }
            0
        }
        WM_MOUSEMOVE => {
            if let Some(i) = idx {
                if !m.dicon_wins[i].hover {
                    m.dicon_wins[i].hover = true;
                    let mut tme = TRACKMOUSEEVENT {
                        cbSize: size_of::<TRACKMOUSEEVENT>() as DWORD,
                        dwFlags: TME_LEAVE,
                        hwndTrack: hwnd,
                        dwHoverTime: 0,
                    };
                    TrackMouseEvent(&mut tme);
                    let ptr: *const DIconWin = &m.dicon_wins[i];
                    m.render_dicon(&*ptr);
                }
                if m.dicon_wins[i].drag {
                    let mut cur = POINT::default();
                    GetCursorPos(&mut cur);
                    let off = m.dicon_wins[i].drag_off;
                    let (nx, ny) = (cur.x - off.0, cur.y - off.1);
                    if !m.dicon_drag_group.is_empty() {
                        let moved_now = m.dicon_wins[i].moved
                            || (nx - m.dicon_wins[i].x).abs() > 3
                            || (ny - m.dicon_wins[i].y).abs() > 3;
                        if moved_now {
                            let group = m.dicon_drag_group.clone();
                            for (j, ox, oy) in group {
                                if let Some(w) = m.dicon_wins.get_mut(j) {
                                    let tx = cur.x - ox;
                                    let ty = cur.y - oy;
                                    w.x = tx;
                                    w.y = ty;
                                    w.moved = true;
                                    SetWindowPos(w.hwnd, null_mut(), tx, ty, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
                                }
                            }
                            m.dicon_wins[i].moved = true;
                        }
                    } else {
                        let (moved, cw, ch) = {
                            let w = &mut m.dicon_wins[i];
                            if (nx - w.x).abs() > 3 || (ny - w.y).abs() > 3 {
                                w.moved = true;
                            }
                            if w.moved {
                                w.x = nx;
                                w.y = ny;
                                SetWindowPos(hwnd, null_mut(), nx, ny, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
                            }
                            (w.moved, w.w, w.h)
                        };
                        if moved {
                            let cx = nx + cw / 2;
                            let cy = ny + ch / 2;
                            let cell = m.dicon_cell_at(cx, cy);
                            if cell != m.dicon_wins[i].drag_cell {
                                m.dicon_wins[i].drag_cell = cell;
                                m.preview_dicon_yield(i, cx, cy);
                            }
                        }
                    }
                }
            }
            0
        }
        WM_LBUTTONUP => {
            if let Some(i) = idx {
                let group = std::mem::take(&mut m.dicon_drag_group);
                let (was_drag, moved, path, cx, cy, from) = {
                    let w = &mut m.dicon_wins[i];
                    let was_drag = w.drag;
                    let moved = w.moved;
                    w.drag = false;
                    w.moved = false;
                    (
                        was_drag,
                        moved,
                        w.path.to_lowercase(),
                        w.x + w.w / 2,
                        w.y + w.h / 2,
                        w.drag_from,
                    )
                };
                if !was_drag {
                    return 0;
                }
                ReleaseCapture();
                if moved {
                    let mut cp = POINT::default();
                    GetCursorPos(&mut cp);
                    if group.len() > 1 {
                        let mut members: Vec<(String, String)> = Vec::new();
                        for &(j, _, _) in &group {
                            if let Some(w) = m.dicon_wins.get_mut(j) {
                                w.drag = false;
                                w.moved = false;
                                members.push((w.path.clone(), w.path.to_lowercase()));
                            }
                        }
                        let fs_dir = m
                            .folder_drop_target_at(cp)
                            .map(|(_, _, d)| d)
                            .or_else(|| {
                                m.any_box_at_point(cp).and_then(|tb| {
                                    if m.boxes[tb].kind == 6 {
                                        let d = m.mapped_box_dir(tb);
                                        if d.is_empty() { None } else { Some(d) }
                                    } else {
                                        m.boxes[tb].browse.as_ref().map(|br| br.cur.clone())
                                    }
                                })
                            });
                        if let Some(dir) = fs_dir {
                            let paths: Vec<String> =
                                members.iter().map(|(orig, _)| orig.clone()).collect();
                            m.move_group_into_folder(&paths, &dir);
                        } else {
                        let target = m
                            .box_at_point(cp)
                            .or_else(|| m.box_at_point(POINT { x: cx, y: cy }));
                        let mut moved_lows: HashSet<String> = HashSet::new();
                        if let Some(bi) = target {
                            let mut added_any = false;
                            for (orig, low) in &members {
                                if m.add_item_path(bi, orig.clone()) {
                                    m.mark_auto_pin(bi, orig);
                                    moved_lows.insert(low.clone());
                                    added_any = true;
                                    crate::log(&format!("桌面整理: 拖入格子 {}", low));
                                }
                            }
                            if added_any {
                                m.persist_unboxed();
                                m.reorder_box(bi);
                                m.persist();
                                m.render_box(bi);
                                for low in &moved_lows {
                                    m.dicon_manual.remove(low);
                                }
                                m.persist_dicon_manual();
                                m.dicon_sel.retain(|p| !moved_lows.contains(p));
                                if let Some(a) = m.dicon_sel_anchor.clone() {
                                    if moved_lows.contains(&a) {
                                        m.dicon_sel_anchor = m.dicon_sel.iter().next().cloned();
                                    }
                                }
                                m.dicon_sig = 0;
                                m.refresh_dicons();
                            }
                        }
                        let rest: Vec<String> = members
                            .iter()
                            .filter(|(_, low)| !moved_lows.contains(low))
                            .map(|(_, low)| low.clone())
                            .collect();
                        if !rest.is_empty() {
                            m.dicon_sel = rest.iter().cloned().collect();
                            m.dicon_sel_anchor = rest.first().cloned();
                            m.place_dicon_group_drop(&rest, cx, cy);
                        }
                        }
                    } else {
                        let orig = m.dicon_wins[i].path.clone();
                        let fs_dir = m
                            .folder_drop_target_at(cp)
                            .map(|(_, _, d)| d)
                            .or_else(|| {
                                m.any_box_at_point(cp).and_then(|tb| {
                                    if m.boxes[tb].kind == 6 {
                                        let d = m.mapped_box_dir(tb);
                                        if d.is_empty() { None } else { Some(d) }
                                    } else {
                                        m.boxes[tb].browse.as_ref().map(|br| br.cur.clone())
                                    }
                                })
                            });
                        let mut handled = false;
                        if let Some(dir) = fs_dir {
                            m.move_group_into_folder(&[orig.clone()], &dir);
                            handled = true;
                        }
                        if !handled {
                        let target = m
                            .box_at_point(cp)
                            .or_else(|| m.box_at_point(POINT { x: cx, y: cy }));
                        if let Some(bi) = target {
                            if m.add_item_path(bi, orig.clone()) {
                                m.mark_auto_pin(bi, &orig);
                                m.persist_unboxed();
                                m.reorder_box(bi);
                                m.persist();
                                m.render_box(bi);
                                m.dicon_manual.remove(&path);
                                m.persist_dicon_manual();
                                m.dicon_sig = 0;
                                crate::log(&format!("桌面整理: 拖入格子 {}", path));
                                m.refresh_dicons();
                                handled = true;
                            }
                        }
                        }
                        if !handled {
                            m.place_dicon_drop(path, cx, cy, Some(from));
                        }
                    }
                } else {
                    m.select_dicon_by_click(i);
                }
            }
            0
        }
        WM_LBUTTONDBLCLK => {
            if let Some(i) = idx {
                let path = m.dicon_wins[i].path.clone();
                open_path(hwnd, &path);
            }
            0
        }
        WM_RBUTTONUP => {
            if let Some(i) = idx {
                m.show_dicon_menu(i);
            }
            0
        }
        WM_MOUSELEAVE => {
            if let Some(i) = idx {
                if m.dicon_wins[i].hover {
                    m.dicon_wins[i].hover = false;
                    let ptr: *const DIconWin = &m.dicon_wins[i];
                    m.render_dicon(&*ptr);
                }
            }
            0
        }
        WM_MOUSEACTIVATE => 3,
        WM_WINDOWPOSCHANGING => {
            force_window_pos_bottom(lparam);
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_TIMER => {
            if wparam as usize == RENAME_TIMER_BOX {
                KillTimer(hwnd, RENAME_TIMER_BOX);
                if let Some(i) = idx {
                    m.begin_dicon_rename(i);
                }
                0
            } else {
                DefWindowProcW(hwnd, msg, wparam, lparam)
            }
        }
        WM_CAPTURECHANGED => {
            if let Some(i) = idx {
                m.dicon_drag_group.clear();
                if m.dicon_wins[i].drag {
                    // 拖动被中断（失去捕获）：恢复拖动前的排布
                    m.dicon_wins[i].drag = false;
                    m.dicon_wins[i].moved = false;
                    m.dicon_sig = 0;
                    m.refresh_dicons();
                }
            }
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

unsafe extern "system" fn marquee_wndproc(
    hwnd: HWND,
    msg: UINT,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_MOUSEACTIVATE => MA_NOACTIVATE,
        0x0084 => -1,
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

unsafe extern "system" fn marquee_mouse_hook(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code >= 0 {
        if let Some(m) = mgr() {
            let msg = wparam as UINT;
            if m.marquee.is_some() {
                if msg == WM_MOUSEMOVE || msg == WM_LBUTTONUP || msg == WM_RBUTTONDOWN {
                    let info = &*(lparam as *const MSLLHOOKSTRUCT);
                    let pt = info.pt;
                    m.marquee_mouse(msg, pt);
                }
            } else if msg == WM_LBUTTONDOWN
                && m.enabled
                && !m.hide_icons
                && !m.dicon_wins.is_empty()
            {
                let info = &*(lparam as *const MSLLHOOKSTRUCT);
                let h = WindowFromPoint(info.pt);
                if !h.is_null() {
                    let root = GetAncestor(h, GA_ROOT);
                    let root = if root.is_null() { h } else { root };
                    if matches!(local_class_name(root).as_str(), "Progman" | "WorkerW") {
                        let ctrl = (GetAsyncKeyState(VK_CONTROL) as u16 & 0x8000) != 0;
                        let base = if ctrl {
                            m.dicon_sel.clone()
                        } else {
                            HashSet::new()
                        };
                        m.marquee = Some(MarqueeState {
                            anchor: (info.pt.x, info.pt.y),
                            moved: false,
                            add: ctrl,
                            base,
                        });
                    }
                }
            }
        }
    }
    CallNextHookEx(null_mut(), code, wparam, lparam)
}

unsafe fn ensure_class(mgr: &mut Manager) {
    if mgr.registered {
        return;
    }
    let cls = wide(BOX_CLASS);
    let wc = WNDCLASSEXW {
        cbSize: size_of::<WNDCLASSEXW>() as UINT,
        style: CS_DBLCLKS,
        lpfnWndProc: Some(box_wndproc),
        cbClsExtra: 0,
        cbWndExtra: 0,
        hInstance: mgr.hinst,
        hIcon: null_mut(),
        hCursor: mgr.cur_arrow,
        hbrBackground: null_mut(),
        lpszMenuName: null(),
        lpszClassName: cls.as_ptr(),
        hIconSm: null_mut(),
    };
    RegisterClassExW(&wc);
    let cls2 = wide(DICON_CLASS);
    let wc2 = WNDCLASSEXW {
        cbSize: size_of::<WNDCLASSEXW>() as UINT,
        style: CS_DBLCLKS,
        lpfnWndProc: Some(dicon_wndproc),
        cbClsExtra: 0,
        cbWndExtra: 0,
        hInstance: mgr.hinst,
        hIcon: null_mut(),
        hCursor: mgr.cur_hand,
        hbrBackground: null_mut(),
        lpszMenuName: null(),
        lpszClassName: cls2.as_ptr(),
        hIconSm: null_mut(),
    };
    RegisterClassExW(&wc2);
    let cls3 = wide(MARQUEE_CLASS);
    let wc3 = WNDCLASSEXW {
        cbSize: size_of::<WNDCLASSEXW>() as UINT,
        style: 0,
        lpfnWndProc: Some(marquee_wndproc),
        cbClsExtra: 0,
        cbWndExtra: 0,
        hInstance: mgr.hinst,
        hIcon: null_mut(),
        hCursor: mgr.cur_arrow,
        hbrBackground: null_mut(),
        lpszMenuName: null(),
        lpszClassName: cls3.as_ptr(),
        hIconSm: null_mut(),
    };
    RegisterClassExW(&wc3);
    let cls4 = wide(DRAG_CLASS);
    let wc4 = WNDCLASSEXW {
        cbSize: size_of::<WNDCLASSEXW>() as UINT,
        style: 0,
        lpfnWndProc: Some(DefWindowProcW),
        cbClsExtra: 0,
        cbWndExtra: 0,
        hInstance: mgr.hinst,
        hIcon: null_mut(),
        hCursor: mgr.cur_arrow,
        hbrBackground: null_mut(),
        lpszMenuName: null(),
        lpszClassName: cls4.as_ptr(),
        hIconSm: null_mut(),
    };
    RegisterClassExW(&wc4);
    mgr.registered = true;
}

unsafe fn mgr() -> Option<&'static mut Manager> {
    let p = MANAGER.load(Ordering::Relaxed);
    if p.is_null() {
        None
    } else {
        Some(&mut *p)
    }
}

pub fn init(scale: f64, dpi: u32) {
    unsafe {
        if !MANAGER.load(Ordering::Relaxed).is_null() {
            return;
        }
        let hinst = GetModuleHandleW(null());
        let px = |d: f64| crate::px(d, scale);
        let m = Box::new(Manager {
            scale,
            dpi,
            hinst,
            boxes: Vec::new(),
            enabled: false,
            hide_icons: false,
            font_title: crate::create_font("Microsoft YaHei UI", px(15.0), true),
            font_label: crate::create_font("Microsoft YaHei UI", px(12.0), false),
            font_hint: crate::create_font("Microsoft YaHei UI", px(13.0), false),
            font_edit: crate::create_font("Microsoft YaHei UI", px(14.0), false),
            cur_arrow: LoadCursorW(null_mut(), IDC_ARROW),
            cur_hand: LoadCursorW(null_mut(), IDC_HAND),
            cur_move: LoadCursorW(null_mut(), IDC_SIZEALL_RES),
            cur_diag: LoadCursorW(null_mut(), IDC_SIZENWSE_RES),
            edit: None,
            registered: false,
            last_auto_sync: 0,
            watch_handles: Vec::new(),
            clean_menu: crate::read_cfg_flag(CFG_CLEAN_MENU, true),
            hidden_paths: HashSet::new(),
            unboxed: HashSet::new(),
            last_hide_sig: 0,
            dicon_wins: Vec::new(),
            dicon_manual: HashMap::new(),
            dicon_font: crate::create_font("Microsoft YaHei UI", px(12.0), false),
            dicon_manual_loaded: false,
            dicon_sig: 0,
            dicon_sel: HashSet::new(),
            dicon_sel_anchor: None,
            dicon_drag_group: Vec::new(),
            marquee: None,
            marquee_hwnd: null_mut(),
            mouse_hook: null_mut(),
            label_line_h: 0,
            panel_opacity: 0.58,
            panel_refract: 1.0,
            box_radius_dip: 8.0,
            text_shadow: true,
            auto_tidy_minutes: 0,
            last_auto_tidy: 0,
            hotkey_on: true,
            boxes_hidden: false,
            open_stats: HashMap::new(),
            drag_path: String::new(),
            known_desktop: HashSet::new(),
            pending_new: Vec::new(),
            drag_hwnd: null_mut(),
            drag_ghost_w: 0,
            drag_ghost_h: 0,
            last_fg: null_mut(),
            refresh_boxes_at: 0,
            last_zorder_check: 0,
        });
        let ptr = Box::into_raw(m);
        MANAGER.store(ptr, Ordering::Relaxed);
        let m = &mut *ptr;
        m.label_line_h = measure_line_height(m.font_label);
        m.load_settings();
        m.last_auto_tidy = GetTickCount64();
        m.load_open_stats();
        ensure_class(m);
        m.load_hidden_state();
        m.load_unboxed();
        m.restore_legacy_hidden();
        m.load_boxes();
        let mut loaded_dirty = m.normalize_box_heights();
        if m.clamp_boxes_to_work_area() {
            loaded_dirty = true;
        }
        if loaded_dirty {
            m.persist();
        }
        publish_desktop_menu_state();
    }
}

pub fn is_enabled() -> bool {
    unsafe { mgr().map(|m| m.enabled).unwrap_or(false) }
}

pub fn hide_icons() -> bool {
    unsafe { mgr().map(|m| m.hide_icons).unwrap_or(false) }
}

pub fn set_enabled(enabled: bool) {
    unsafe {
        let Some(m) = mgr() else {
            return;
        };
        m.enabled = enabled;
        if enabled {
            if m.boxes.is_empty() {
                m.new_box();
            } else {
                m.create_all();
            }
            m.rebuild_watches();
            m.sync_auto_boxes();
            m.known_desktop = collect_desktop_paths()
                .iter()
                .map(|p| p.to_lowercase())
                .collect();
            m.refresh_all_zorder();
            set_desktop_icons_visible(false);
            m.last_hide_sig = m.hidden_sig();
            m.refresh_dicons();
            m.ensure_mouse_hook();
        } else {
            if m.edit.is_some() {
                m.finish_rename(true);
            }
            m.marquee = None;
            m.hide_marquee_window();
            m.dicon_sel.clear();
            m.dicon_sel_anchor = None;
            for i in 0..m.boxes.len() {
                m.destroy_window(i);
            }
            m.destroy_dicon_wins();
            set_desktop_icons_visible(true);
            m.last_hide_sig = m.hidden_sig();
        }
        if enabled {
            m.last_auto_tidy = GetTickCount64();
        }
        apply_hotkey();
        publish_desktop_menu_state();
    }
}

pub fn set_hide_icons(hide: bool) {
    unsafe {
        let Some(m) = mgr() else { return };
        m.hide_icons = hide;
        if m.enabled {
            set_desktop_icons_visible(false);
            if hide {
                m.destroy_dicon_wins();
            } else {
                m.refresh_dicons();
            }
        } else {
            set_desktop_icons_visible(!hide);
        }
        publish_desktop_menu_state();
    }
}

pub unsafe fn on_explorer_restarted() {
    if let Some(m) = mgr() {
        if m.hide_icons {
            set_desktop_icons_visible(false);
        }
        if m.enabled {
            for b in m.boxes.iter_mut() {
                if !b.hwnd.is_null() && IsWindow(b.hwnd) == 0 {
                    b.hwnd = null_mut();
                }
            }
            for w in m.dicon_wins.iter_mut() {
                if !w.hwnd.is_null() && IsWindow(w.hwnd) == 0 {
                    w.hwnd = null_mut();
                }
            }
            m.destroy_dicon_wins();
            m.create_all();
            m.refresh_all_zorder();
            set_desktop_icons_visible(false);
            m.refresh_dicons();
        }
    }
}

pub fn append_menu(menu: HMENU) {
    unsafe {
        let Some(m) = mgr() else { return };
        let sub = CreatePopupMenu();
        if sub.is_null() {
            return;
        }
        let add = |flags: UINT, id: usize, text: &str| {
            let w = wide(text);
            AppendMenuW(sub, flags, id, w.as_ptr());
        };
        add(
            MF_STRING | if m.enabled { MF_CHECKED } else { 0 },
            M_ORG_ENABLE,
            "启用桌面整理",
        );
        add(MF_SEPARATOR, 0, "");
        add(MF_STRING, M_ORG_NEW, "新建格子");
        add(MF_STRING, M_ORG_NEW_MAP, "新建映射文件夹…");
        add(MF_STRING, M_ORG_TIDY, "一键整理桌面");
        add(
            MF_STRING | if m.hide_icons { MF_CHECKED } else { 0 },
            M_ORG_HIDE_ICONS,
            "隐藏桌面图标",
        );
        add(
            MF_STRING | if m.clean_menu { MF_CHECKED } else { 0 },
            M_ORG_CLEAN,
            "净化桌面右键菜单",
        );
        add(
            MF_STRING | if m.hotkey_on { MF_CHECKED } else { 0 },
            M_ORG_HOTKEY,
            "热键隐藏/显示格子 (Ctrl+Alt+D)",
        );
        let tidy_menu = CreatePopupMenu();
        if !tidy_menu.is_null() {
            let cur = m.auto_tidy_minutes;
            let vals: [(usize, &str, u32); 4] = [
                (M_AUTO_TIDY_0, "关闭", 0),
                (M_AUTO_TIDY_30, "每 30 分钟", 30),
                (M_AUTO_TIDY_60, "每 1 小时", 60),
                (M_AUTO_TIDY_DAY, "每天", 1440),
            ];
            for (id, label, v) in vals {
                let w = wide(label);
                AppendMenuW(
                    tidy_menu,
                    MF_STRING | if cur == v { MF_CHECKED } else { 0 },
                    id,
                    w.as_ptr(),
                );
            }
            let wt = wide("定时整理");
            AppendMenuW(sub, MF_POPUP, tidy_menu as usize, wt.as_ptr());
        }
        let w = wide("桌面整理");
        AppendMenuW(menu, MF_POPUP, sub as usize, w.as_ptr());
    }
}

pub fn handle_menu_command(cmd: usize) -> bool {
    unsafe {
        let Some(m) = mgr() else { return false };
        match cmd {
            M_ORG_ENABLE => {
                let en = !m.enabled;
                set_enabled(en);
                crate::write_cfg_flag(CFG_ENABLED, en);
                crate::log(&format!("桌面整理 = {}", if en { "True" } else { "False" }));
                true
            }
            M_ORG_NEW => {
                if !m.enabled {
                    m.enabled = true;
                    crate::write_cfg_flag(CFG_ENABLED, true);
                    m.enable_core();
                }
                m.new_box();
                m.refresh_all_zorder();
                set_desktop_icons_visible(false);
                m.refresh_dicons();
                crate::log("桌面整理: 新建格子");
                true
            }
            M_ORG_NEW_MAP => {
                let owner = crate::main_hwnd();
                if let Some(dir) = pick_folder_dialog(owner, None) {
                    if !m.enabled {
                        m.enabled = true;
                        crate::write_cfg_flag(CFG_ENABLED, true);
                        m.enable_core();
                    }
                    let title = Path::new(&dir)
                        .file_name()
                        .map(|s| s.to_string_lossy().to_string())
                        .filter(|s| !s.is_empty())
                        .unwrap_or_else(|| "映射文件夹".to_string());
                    let idx = m.new_box_with(&title, Vec::new());
                    m.boxes[idx].kind = 6;
                    m.boxes[idx].map_root = dir;
                    m.boxes[idx].map_sub.clear();
                    m.rebuild_watches();
                    m.sync_mapped_box(idx);
                    m.reorder_box(idx);
                    m.persist();
                    m.render_box(idx);
                    m.refresh_dicons();
                    crate::log(&format!("桌面整理: 新建映射文件夹 {}", m.boxes[idx].title));
                }
                true
            }
            M_ORG_HIDE_ICONS => {
                let h = !m.hide_icons;
                set_hide_icons(h);
                crate::write_cfg_flag(CFG_HIDE_ICONS, h);
                crate::log(&format!("隐藏桌面图标 = {}", if h { "True" } else { "False" }));
                true
            }
            M_ORG_CLEAN => {
                let v = !m.clean_menu;
                m.clean_menu = v;
                crate::write_cfg_flag(CFG_CLEAN_MENU, v);
                publish_desktop_menu_state();
                crate::log(&format!("净化桌面右键菜单 = {}", if v { "True" } else { "False" }));
                true
            }
            M_ORG_TIDY => {
                if !m.enabled {
                    m.enabled = true;
                    crate::write_cfg_flag(CFG_ENABLED, true);
                    m.enable_core();
                }
                let msg = m.tidy_desktop();
                m.refresh_all_zorder();
                set_desktop_icons_visible(false);
                m.refresh_dicons();
                crate::show_tip(&msg, "一键整理桌面", m.scale, m.dpi);
                true
            }
            M_ORG_HOTKEY => {
                m.hotkey_on = !m.hotkey_on;
                crate::write_cfg_flag("DESKORG_HOTKEY", m.hotkey_on);
                apply_hotkey();
                crate::log(&format!("桌面整理热键 = {}", if m.hotkey_on { "True" } else { "False" }));
                true
            }
            M_AUTO_TIDY_0 | M_AUTO_TIDY_30 | M_AUTO_TIDY_60 | M_AUTO_TIDY_DAY => {
                let v = match cmd {
                    M_AUTO_TIDY_30 => 30,
                    M_AUTO_TIDY_60 => 60,
                    M_AUTO_TIDY_DAY => 1440,
                    _ => 0,
                };
                m.auto_tidy_minutes = v;
                m.last_auto_tidy = GetTickCount64();
                crate::write_cfg_values(&[("DESKORG_AUTO_TIDY", &v.to_string())]);
                crate::log(&format!("桌面整理定时整理 = {} 分钟", v));
                true
            }
            _ => false,
        }
    }
}

pub unsafe fn on_foreground_changed() {
    let Some(m) = mgr() else { return };
    if !m.enabled || m.boxes_hidden {
        return;
    }
    let fg = GetForegroundWindow();
    if fg == m.last_fg {
        return;
    }
    m.last_fg = fg;
    // 等窗口关闭/最小化动画结束后再统一重抓背景，避免抓到过渡中的深色画面
    m.refresh_boxes_at = GetTickCount64() + 260;
}

pub fn apply_hotkey() {
    unsafe {
        let Some(m) = mgr() else { return };
        let hwnd = crate::main_hwnd();
        if hwnd.is_null() {
            return;
        }
        let _ = UnregisterHotKey(hwnd, HOTKEY_BOXES_ID as i32);
        if m.hotkey_on && m.enabled {
            let ok = RegisterHotKey(
                hwnd,
                HOTKEY_BOXES_ID as i32,
                MOD_CONTROL | MOD_ALT | MOD_NOREPEAT,
                0x44,
            );
            crate::log(&format!("桌面整理热键注册 = {} (Ctrl+Alt+D)", ok != 0));
        }
    }
}

pub fn on_hotkey() {
    unsafe {
        let Some(m) = mgr() else { return };
        m.toggle_boxes_hidden();
    }
}

pub fn on_display_changed_hook() {
    unsafe {
        if let Some(m) = mgr() {
            m.on_display_changed();
        }
    }
}

pub unsafe fn tick() {
    let Some(m) = mgr() else { return };
    if !m.enabled {
        return;
    }
    let now = GetTickCount64();
    let mut fs_changed = false;
    for h in m.watch_handles.iter() {
        if WaitForSingleObject(*h, 0) == WAIT_OBJECT_0 {
            FindNextChangeNotification(*h);
            fs_changed = true;
        }
    }
    let mut need_dicon_refresh = false;
    if fs_changed || now.saturating_sub(m.last_auto_sync) >= 15000 {
        m.last_auto_sync = now;
        let all_desktop = collect_desktop_paths();
        let all_lows: HashSet<String> = all_desktop.iter().map(|p| p.to_lowercase()).collect();
        if fs_changed {
            // 新出现在桌面的项目若属于综合格其它标签分类，自动切到对应标签再收纳
            let new_items: Vec<&String> = all_desktop
                .iter()
                .filter(|p| !m.known_desktop.contains(&p.to_lowercase()))
                .collect();
            if !new_items.is_empty() {
                m.pending_new = new_items
                    .iter()
                    .filter(|p| !m.unboxed.contains(&p.to_lowercase()))
                    .map(|p| p.to_lowercase())
                    .collect();
                if let Some(ci) = m.boxes.iter().position(|b| b.kind == 5) {
                    let mut cand: Option<(u64, u8)> = None;
                    for p in &new_items {
                        if m.unboxed.contains(&p.to_lowercase()) {
                            continue;
                        }
                        let Some(g) = combo_group_for_path(p) else { continue };
                        let t = item_created_time(p);
                        if cand.map_or(true, |(ct, _)| t >= ct) {
                            cand = Some((t, g));
                        }
                    }
                    if let Some((_, g)) = cand {
                        if m.boxes[ci].group != g {
                            m.boxes[ci].group = g;
                            m.boxes[ci].tab_anim_init = false;
                            m.boxes[ci].scroll = 0;
                            crate::log(&format!(
                                "桌面整理: 新项目自动切换到「{}」标签",
                                GROUP_TABS[g as usize].0
                            ));
                        }
                    }
                }
            }
        }
        m.known_desktop = all_lows;
        m.sync_auto_boxes_notify(true);
        m.pending_new.clear();
        let n = m.boxes.len();
        for i in 0..n {
            if m.boxes[i].kind == 6 {
                m.sync_mapped_box(i);
            }
        }
        need_dicon_refresh = true;
    }
    let sig = m.hidden_sig();
    if sig != m.last_hide_sig {
        m.last_hide_sig = sig;
        need_dicon_refresh = true;
    }
    if need_dicon_refresh {
        m.refresh_dicons();
    }
    if m.auto_tidy_minutes > 0
        && now.saturating_sub(m.last_auto_tidy) >= m.auto_tidy_minutes as u64 * 60_000
    {
        m.last_auto_tidy = now;
        let msg = m.tidy_desktop();
        crate::log(&format!("桌面整理: 定时整理 {}", msg));
        set_desktop_icons_visible(false);
        m.refresh_dicons();
    }
    if now.saturating_sub(m.last_zorder_check) >= 300 {
        m.last_zorder_check = now;
        let mut mine: Vec<HWND> = Vec::new();
        for b in m.boxes.iter() {
            if !b.hwnd.is_null() && IsWindow(b.hwnd) != 0 && IsWindowVisible(b.hwnd) != 0 {
                mine.push(b.hwnd);
            }
        }
        for w in m.dicon_wins.iter() {
            if !w.hwnd.is_null() && IsWindow(w.hwnd) != 0 && IsWindowVisible(w.hwnd) != 0 {
                mine.push(w.hwnd);
            }
        }
        lower_raised_desktop_windows(&mine);
    }
    if m.refresh_boxes_at != 0 && now >= m.refresh_boxes_at {
        m.refresh_boxes_at = 0;
        let targets: Vec<(usize, HWND, i32, i32, i32, i32)> = m
            .boxes
            .iter()
            .enumerate()
            .filter(|(_, b)| {
                !b.hwnd.is_null() && IsWindow(b.hwnd) != 0 && IsWindowVisible(b.hwnd) != 0
            })
            .map(|(i, b)| (i, b.hwnd, b.x, b.y, b.w, b.h))
            .collect();
        for (i, hwnd, x, y, w, h) in targets {
            if !box_occluded(hwnd, x, y, w, h) {
                m.render_box(i);
            }
        }
    }
    for i in 0..m.boxes.len() {
        let b = &m.boxes[i];
        if b.hwnd.is_null() || IsWindow(b.hwnd) == 0 || IsWindowVisible(b.hwnd) == 0 {
            continue;
        }
        if b.drag_mode == 0 && b.scroll_show_until != 0 && now >= b.scroll_show_until {
            m.boxes[i].scroll_show_until = 0;
            m.render_box_cached(i);
        }
        let notice = m.boxes[i].notice_start;
        if notice != 0 {
            if now >= notice + AUTO_NOTICE_MS {
                m.boxes[i].notice_start = 0;
            }
            m.render_box_cached(i);
        }
        let b = &m.boxes[i];
        if b.drag_mode != 0 {
            continue;
        }
        if b.sel_flash_until != 0 && now >= b.sel_flash_until {
            m.boxes[i].sel_flash_until = 0;
            if !m.boxes[i].multi_sel.is_empty() || m.boxes[i].sel_anchor.is_some() {
                m.boxes[i].multi_sel.clear();
                m.boxes[i].sel_anchor = None;
                m.render_box_cached(i);
            }
        }
        let b = &m.boxes[i];
        if now.saturating_sub(b.last_render) >= 700 {
            m.render_box(i);
        }
    }
}

pub fn shutdown() {
    unsafe {
        let p = MANAGER.load(Ordering::Relaxed);
        if p.is_null() {
            return;
        }
        let m = &mut *p;
        if m.enabled {
            m.persist();
        }
        for h in m.watch_handles.drain(..) {
            FindCloseChangeNotification(h);
        }
        m.enabled = false;
        m.destroy_dicon_wins();
        set_desktop_icons_visible(true);
        let dm = DM_VIEW.load(Ordering::Relaxed);
        if !dm.is_null() {
            (*dm).enabled = 0;
            (*dm).version = 1;
        }
        if m.edit.is_some() {
            m.finish_rename(true);
        }
        for i in 0..m.boxes.len() {
            m.destroy_window(i);
        }
        for b in m.boxes.iter_mut() {
            b.items.clear();
        }
        if !m.dicon_font.is_null() {
            DeleteObject(m.dicon_font);
        }
        if !m.font_title.is_null() {
            DeleteObject(m.font_title);
        }
        if !m.font_label.is_null() {
            DeleteObject(m.font_label);
        }
        if !m.font_hint.is_null() {
            DeleteObject(m.font_hint);
        }
        if !m.font_edit.is_null() {
            DeleteObject(m.font_edit);
        }
        drop(Box::from_raw(p));
        MANAGER.store(null_mut(), Ordering::Relaxed);
    }
}
