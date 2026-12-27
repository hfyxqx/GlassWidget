use crate::win32::*;
use std::ffi::c_void;
use std::mem::{size_of, zeroed};
use std::ptr::{null, null_mut};

const PROCESS_QUERY_INFORMATION: DWORD = 0x0400;
const MIN_WORKING_SET_BYTES: usize = 16 * 1024 * 1024;
const INVALID_HANDLE_VALUE: HANDLE = -1isize as HANDLE;
const SYSTEM_MEMORY_LIST_INFORMATION: u32 = 80;
const MEMORY_PURGE_STANDBY_LIST: u32 = 4;

const SKIP_NAMES: &[&str] = &[
    "system",
    "registry",
    "memcompression",
    "secure system",
    "system idle process",
    "smss.exe",
    "csrss.exe",
    "wininit.exe",
    "services.exe",
    "lsass.exe",
    "winlogon.exe",
    "fontdrvhost.exe",
    "dwm.exe",
];

pub struct CleanResult {
    pub freed_mb: u64,
    pub trimmed: u32,
    pub standby_purged: bool,
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

unsafe fn available_phys() -> u64 {
    let mut st: MEMORYSTATUSEX = zeroed();
    st.dwLength = size_of::<MEMORYSTATUSEX>() as DWORD;
    if GlobalMemoryStatusEx(&mut st) == 0 {
        0
    } else {
        st.ullAvailPhys
    }
}

unsafe fn purge_standby_list() -> bool {
    let mut token: HANDLE = null_mut();
    if OpenProcessToken(
        GetCurrentProcess(),
        TOKEN_ADJUST_PRIVILEGES | TOKEN_QUERY,
        &mut token,
    ) == 0
    {
        return false;
    }
    let mut luid = LUID::default();
    let name = wide("SeProfileSingleProcessPrivilege");
    let mut done = false;
    if LookupPrivilegeValueW(null(), name.as_ptr(), &mut luid) != 0 {
        let mut tp = TOKEN_PRIVILEGES::default();
        tp.PrivilegeCount = 1;
        tp.Privileges[0].Luid = luid;
        tp.Privileges[0].Attributes = SE_PRIVILEGE_ENABLED;
        if AdjustTokenPrivileges(token, 0, &tp, 0, null_mut(), null_mut()) != 0
            && GetLastError() == 0
        {
            let ntdll = GetModuleHandleW(wide("ntdll.dll").as_ptr());
            if !ntdll.is_null() {
                let p = GetProcAddress(ntdll, b"NtSetSystemInformation\0".as_ptr());
                if !p.is_null() {
                    let f: unsafe extern "system" fn(u32, *mut c_void, u32) -> i32 =
                        std::mem::transmute(p);
                    let mut cmd = MEMORY_PURGE_STANDBY_LIST;
                    done = f(
                        SYSTEM_MEMORY_LIST_INFORMATION,
                        &mut cmd as *mut u32 as *mut c_void,
                        size_of::<u32>() as u32,
                    ) >= 0;
                }
            }
        }
    }
    CloseHandle(token);
    done
}

pub fn clean_memory() -> CleanResult {
    unsafe {
        let before = available_phys();
        let self_pid = GetCurrentProcessId();
        let fg = GetForegroundWindow();
        let mut fg_pid: DWORD = 0;
        if !fg.is_null() {
            GetWindowThreadProcessId(fg, &mut fg_pid);
        }
        let mut trimmed: u32 = 0;
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap != INVALID_HANDLE_VALUE && !snap.is_null() {
            let mut pe: PROCESSENTRY32W = zeroed();
            pe.dwSize = size_of::<PROCESSENTRY32W>() as DWORD;
            let mut ok = Process32FirstW(snap, &mut pe) != 0;
            while ok {
                let pid = pe.th32ProcessID;
                let end = pe
                    .szExeFile
                    .iter()
                    .position(|&c| c == 0)
                    .unwrap_or(pe.szExeFile.len());
                let name = String::from_utf16_lossy(&pe.szExeFile[..end]).to_lowercase();
                if pid > 4
                    && pid != self_pid
                    && pid != fg_pid
                    && !SKIP_NAMES.contains(&name.as_str())
                {
                    let h = OpenProcess(PROCESS_QUERY_INFORMATION | PROCESS_SET_QUOTA, 0, pid);
                    if !h.is_null() {
                        let mut pmc: PROCESS_MEMORY_COUNTERS = zeroed();
                        pmc.cb = size_of::<PROCESS_MEMORY_COUNTERS>() as DWORD;
                        if K32GetProcessMemoryInfo(h, &mut pmc, pmc.cb) != 0
                            && pmc.WorkingSetSize >= MIN_WORKING_SET_BYTES
                            && K32EmptyWorkingSet(h) != 0
                        {
                            trimmed += 1;
                        }
                        CloseHandle(h);
                    }
                }
                ok = Process32NextW(snap, &mut pe) != 0;
            }
            CloseHandle(snap);
        }
        let standby = purge_standby_list();
        std::thread::sleep(std::time::Duration::from_millis(220));
        let after = available_phys();
        let freed_bytes = after.saturating_sub(before);
        let freed_mb = freed_bytes / (1024 * 1024);
        let res = CleanResult {
            freed_mb,
            trimmed,
            standby_purged: standby,
        };
        crate::log(&format!(
            "内存清理: 释放 {} MB（可用 {} → {} MB，回收进程 {} 个{}）",
            freed_mb,
            before / (1024 * 1024),
            after / (1024 * 1024),
            trimmed,
            if standby { "，已清待机列表" } else { "" }
        ));
        res
    }
}
