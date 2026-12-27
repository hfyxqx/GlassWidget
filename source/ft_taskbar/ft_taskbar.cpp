// Lightweight XAML-diagnostics hook to change the Windows 11 taskbar background.
// Independent implementation; no third-party source included.
#include <windows.h>
#include <unknwn.h>
#include <objbase.h>
#include <ocidl.h>
#include <commctrl.h>
#include <shellapi.h>
#include <shlobj.h>
#include <shlguid.h>
#include <exdisp.h>
#include <vector>
#include <string>
#include <string_view>
#include <thread>
#include <cstdio>
#include <winrt/base.h>
#include <winrt/Windows.Foundation.h>
#include <winrt/Windows.UI.h>
#include <winrt/Windows.System.h>
#include <winrt/Windows.UI.Xaml.h>
#include <winrt/Windows.UI.Xaml.Media.h>
#include <winrt/Windows.UI.Xaml.Shapes.h>
#include <xamlom.h>

#pragma comment(lib, "windowsapp.lib")
#pragma comment(lib, "user32.lib")
#pragma comment(lib, "shell32.lib")
#pragma comment(lib, "ole32.lib")
#pragma comment(lib, "oleaut32.lib")
#pragma comment(lib, "advapi32.lib")
#pragma comment(lib, "comctl32.lib")
#pragma comment(lib, "gdi32.lib")

namespace wux = winrt::Windows::UI::Xaml;
namespace wuxm = winrt::Windows::UI::Xaml::Media;
namespace wuxs = winrt::Windows::UI::Xaml::Shapes;

static HINSTANCE g_hinst = nullptr;
static const GUID CLSID_FtTapSite = { 0x5f2c2f6a, 0x1d55, 0x4e0c, { 0x98, 0x2c, 0x7d, 0x33, 0x11, 0xaa, 0x4b, 0x71 } };

static void LogA(const char* msg) {
    wchar_t tmp[MAX_PATH];
    DWORD n = GetTempPathW(MAX_PATH, tmp);
    if (!n) return;
    std::wstring path(tmp, n);
    path += L"ft_taskbar.log";
    HANDLE h = CreateFileW(path.c_str(), FILE_APPEND_DATA, FILE_SHARE_READ | FILE_SHARE_WRITE, nullptr, OPEN_ALWAYS, FILE_ATTRIBUTE_NORMAL, nullptr);
    if (h == INVALID_HANDLE_VALUE) return;
    SYSTEMTIME st; GetLocalTime(&st);
    char line[512];
    int len = snprintf(line, sizeof(line), "[%02d:%02d:%02d.%03d pid=%lu tid=%lu] %s\r\n", st.wHour, st.wMinute, st.wSecond, st.wMilliseconds, GetCurrentProcessId(), GetCurrentThreadId(), msg);
    DWORD wr = 0;
    SetFilePointer(h, 0, nullptr, FILE_END);
    WriteFile(h, line, (DWORD)len, &wr, nullptr);
    CloseHandle(h);
}

static void LogHr(const char* what, HRESULT hr) {
    char buf[256];
    snprintf(buf, sizeof(buf), "%s hr=0x%08lX", what, (unsigned long)hr);
    LogA(buf);
}

struct SharedState {
    uint32_t version;
    uint32_t accent; // 0 normal, 1 opaque, 2 clear, 3 blur, 4 acrylic
    uint32_t color;  // 0xAARRGGBB
    uint32_t seq;
    uint32_t pid;    // owner process id
};

static HANDLE g_map = nullptr;
static SharedState* g_shared = nullptr;

static bool ReadShared(SharedState& out) {
    if (!g_shared) {
        g_map = OpenFileMappingW(FILE_MAP_READ, FALSE, L"Local\\FloatingToolsTaskbarState");
        if (g_map) {
            g_shared = (SharedState*)MapViewOfFile(g_map, FILE_MAP_READ, 0, 0, sizeof(SharedState));
            if (!g_shared) { CloseHandle(g_map); g_map = nullptr; }
        }
    }
    if (!g_shared) return false;
    memcpy(&out, g_shared, sizeof(out));
    return out.version == 3;
}

static bool ProcessAlive(DWORD pid) {
    if (!pid) return true;
    HANDLE h = OpenProcess(SYNCHRONIZE, FALSE, pid);
    if (!h) return false;
    bool alive = WaitForSingleObject(h, 0) == WAIT_TIMEOUT;
    CloseHandle(h);
    return alive;
}

// ---------- taskbar subclass to paint black behind the XAML ----------
static void ApplyAll(const SharedState& st);
static HWND g_taskbarWnd = nullptr;
static bool g_subclassed = false;
static const UINT WM_FT_APPLY = WM_APP + 0x54;

static LRESULT CALLBACK SubclassProc(HWND h, UINT msg, WPARAM w, LPARAM l, UINT_PTR id, DWORD_PTR) {
    if (msg == WM_PAINT) {
        RECT rc;
        if (GetClientRect(h, &rc)) {
            HDC dc = GetDCEx(h, nullptr, DCX_WINDOW | DCX_CACHE);
            if (dc) {
                FillRect(dc, &rc, (HBRUSH)GetStockObject(BLACK_BRUSH));
                ReleaseDC(h, dc);
            }
        }
    } else if (msg == WM_FT_APPLY) {
        // 在任务栏窗口所属线程执行 XAML 操作：形状对象只允许在其创建线程访问，
        // 在其它线程（例如 DispatcherQueueTimer 所在线程）直接改 Fill 会得到 RPC_E_WRONG_THREAD。
        SharedState st{};
        if (ReadShared(st)) {
            if (st.pid && !ProcessAlive(st.pid)) {
                st.accent = 0;
            }
            ApplyAll(st);
        }
        return 0;
    } else if (msg == WM_NCDESTROY) {
        RemoveWindowSubclass(h, SubclassProc, id);
        if (h == g_taskbarWnd) {
            g_taskbarWnd = nullptr;
            g_subclassed = false;
        }
    }
    return DefSubclassProc(h, msg, w, l);
}

static BOOL CALLBACK EnumTaskbarProc(HWND h, LPARAM) {
    wchar_t cls[128];
    if (GetClassNameW(h, cls, 128)) {
        if (wcscmp(cls, L"Shell_TrayWnd") == 0) {
            g_taskbarWnd = h;
            SetWindowSubclass(h, SubclassProc, 0x4654, 0);
        } else if (wcscmp(cls, L"Shell_SecondaryTrayWnd") == 0) {
            SetWindowSubclass(h, SubclassProc, 0x4654, 0);
        }
    }
    return TRUE;
}
static void EnsureTaskbarSubclass() {
    if (!g_subclassed) {
        g_subclassed = true;
        EnumWindows(EnumTaskbarProc, 0);
    }
}

// ---------- desktop right-click clean menu hook ----------
struct DeskMenuShared {
    uint32_t version;
    uint32_t enabled;
    uint32_t hideIcons;
    uint32_t orgEnabled;
    uint32_t pid;
};
static HANDLE g_dmMap = nullptr;
static DeskMenuShared* g_dmView = nullptr;
static bool ReadDeskMenuState(DeskMenuShared& out) {
    if (!g_dmView) {
        g_dmMap = OpenFileMappingW(FILE_MAP_READ, FALSE, L"Local\\FloatingToolsDesktopMenuState");
        if (g_dmMap) {
            g_dmView = (DeskMenuShared*)MapViewOfFile(g_dmMap, FILE_MAP_READ, 0, 0, sizeof(DeskMenuShared));
            if (!g_dmView) { CloseHandle(g_dmMap); g_dmMap = nullptr; }
        }
    }
    if (!g_dmView) return false;
    memcpy(&out, g_dmView, sizeof(out));
    return out.version == 1;
}
static UINT g_msgDeskCmd = 0;
static bool g_deskSubclassed = false;

static HWND FindListViewUnder(HWND h) {
    wchar_t cls[64] = {};
    GetClassNameW(h, cls, 64);
    if (wcscmp(cls, L"SysListView32") == 0) return h;
    return FindWindowExW(h, nullptr, L"SysListView32", nullptr);
}

static bool IsBlankDesktopPoint(HWND h, LPARAM l) {
    POINT pt{ (short)LOWORD(l), (short)HIWORD(l) };
    if (pt.x == -1 && pt.y == -1) GetCursorPos(&pt);
    HWND lv = FindListViewUnder(h);
    if (lv && IsWindowVisible(lv)) {
        POINT c = pt;
        ScreenToClient(lv, &c);
        LVHITTESTINFO hti{};
        hti.pt = c;
        SendMessageW(lv, LVM_HITTEST, 0, (LPARAM)&hti);
        if (hti.iItem >= 0) return false;
    }
    return true;
}

static void ShowCleanDesktopMenu(HWND owner, const DeskMenuShared& st) {
    HWND top = GetAncestor(owner, GA_ROOT);
    if (!top) top = owner;
    POINT pt{};
    GetCursorPos(&pt);
    HRESULT cohr = CoInitializeEx(nullptr, COINIT_APARTMENTTHREADED);
    bool didCoInit = (cohr == S_OK);
    IShellWindows* psw = nullptr;
    IDispatch* disp = nullptr;
    IServiceProvider* sp = nullptr;
    IShellBrowser* sb = nullptr;
    IShellView* sv = nullptr;
    IContextMenu* cm = nullptr;
    HMENU m = nullptr;
    UINT idCmdFirst = 1;
    bool shellOk = false;
    HRESULT hrSw = CoCreateInstance(CLSID_ShellWindows, nullptr, CLSCTX_LOCAL_SERVER, IID_PPV_ARGS(&psw));
    if (SUCCEEDED(hrSw) && psw) {
        VARIANT v;
        VariantInit(&v);
        long hwndDesk = 0;
        if (SUCCEEDED(psw->FindWindowSW(&v, &v, SWC_DESKTOP, &hwndDesk, SWFO_NEEDDISPATCH, &disp)) && disp) {
            if (SUCCEEDED(disp->QueryInterface(IID_PPV_ARGS(&sp))) && sp) {
                if (SUCCEEDED(sp->QueryService(SID_STopLevelBrowser, IID_PPV_ARGS(&sb))) && sb) {
                    if (SUCCEEDED(sb->QueryActiveShellView(&sv)) && sv) {
                        if (SUCCEEDED(sv->GetItemObject(SVGIO_BACKGROUND, IID_PPV_ARGS(&cm))) && cm) {
                            shellOk = true;
                        }
                    }
                }
            }
        }
    }
    if (shellOk) {
        m = CreatePopupMenu();
        if (m && SUCCEEDED(cm->QueryContextMenu(m, 0, idCmdFirst, 0x6FFF, CMF_NORMAL | CMF_EXPLORE))) {
            // 只保留 Windows 自带菜单项，去掉第三方软件注入的项
            {
                int cnt0 = GetMenuItemCount(m);
                for (int i = cnt0 - 1; i >= 0; --i) {
                    wchar_t txt[160] = {};
                    GetMenuStringW(m, i, txt, 159, MF_BYPOSITION);
                    if (!txt[0]) continue;
                    HMENU sm = GetSubMenu(m, i);
                    bool keep = false;
                    if (wcsstr(txt, L"新建") && sm) keep = true;
                    else if (wcsstr(txt, L"查看")) keep = true;
                    else if (wcsstr(txt, L"排序方式")) keep = true;
                    else if (wcsstr(txt, L"刷新")) keep = true;
                    else if (wcsstr(txt, L"粘贴")) keep = true;
                    else if (wcsstr(txt, L"显示设置")) keep = true;
                    else if (wcsstr(txt, L"个性化")) keep = true;
                    else if (wcsstr(txt, L"终端")) keep = true;
                    else if (wcsstr(txt, L"属性")) keep = true;
                    if (!keep) DeleteMenu(m, i, MF_BYPOSITION);
                }
            }
            // 保留系统原生菜单项（不再按白名单删除，避免丢失属性/终端等系统功能）
            for (int guard = 0; guard < 64; ++guard) {
                int n = GetMenuItemCount(m);
                bool removed = false;
                for (int i = n - 1; i >= 0; --i) {
                    wchar_t t[8] = {};
                    GetMenuStringW(m, i, t, 7, MF_BYPOSITION);
                    if (t[0] == 0) {
                        bool prevSep = (i == 0);
                        bool nextSep = (i == n - 1);
                        if (!prevSep) { wchar_t t2[8] = {}; GetMenuStringW(m, i - 1, t2, 7, MF_BYPOSITION); prevSep = (t2[0] == 0); }
                        if (!nextSep) { wchar_t t3[8] = {}; GetMenuStringW(m, i + 1, t3, 7, MF_BYPOSITION); nextSep = (t3[0] == 0); }
                        if (prevSep || nextSep) { DeleteMenu(m, i, MF_BYPOSITION); removed = true; }
                    }
                }
                if (!removed) break;
            }
            // 主动初始化剩余系统延迟子菜单（查看/排序方式/新建等），避免子菜单为空
            {
                IContextMenu3* p3 = nullptr;
                IContextMenu2* p2 = nullptr;
                if (FAILED(cm->QueryInterface(IID_PPV_ARGS(&p3)))) p3 = nullptr;
                if (!p3 && FAILED(cm->QueryInterface(IID_PPV_ARGS(&p2)))) p2 = nullptr;
                int sc = GetMenuItemCount(m);
                for (int si = 0; si < sc; ++si) {
                    HMENU sm = GetSubMenu(m, si);
                    if (!sm) continue;
                    if (p3) {
                        LRESULT res = 0;
                        p3->HandleMenuMsg2(WM_INITMENUPOPUP, (WPARAM)sm, (LPARAM)MAKELONG(si, 0), &res);
                    } else if (p2) {
                        p2->HandleMenuMsg(WM_INITMENUPOPUP, (WPARAM)sm, (LPARAM)MAKELONG(si, 0));
                    }
                }
                if (p3) p3->Release();
                if (p2) p2->Release();
            }
            int insertPos = -1;
            int cnt = GetMenuItemCount(m);
            for (int i = 0; i < cnt; ++i) {
                wchar_t txt[64] = {};
                GetMenuStringW(m, i, txt, 63, MF_BYPOSITION);
                MENUITEMINFOW mii{};
                mii.cbSize = sizeof(mii);
                mii.fMask = MIIM_SUBMENU;
                GetMenuItemInfoW(m, i, TRUE, &mii);
                if (wcsstr(txt, L"新建") && mii.hSubMenu) { insertPos = i; break; }
            }
            HMENU sub = CreatePopupMenu();
            if (sub) {
                AppendMenuW(sub, MF_STRING, 0x9001, L"一键整理桌面");
                AppendMenuW(sub, MF_STRING, 0x9002, L"新建格子");
                AppendMenuW(sub, MF_STRING, 0x9006, L"新建映射文件夹…");
                AppendMenuW(sub, MF_STRING | (st.hideIcons ? MF_CHECKED : 0), 0x9004, st.hideIcons ? L"显示桌面图标" : L"隐藏桌面图标");
                if (insertPos < 0) insertPos = cnt;
                InsertMenuW(m, insertPos, MF_BYPOSITION | MF_SEPARATOR, 0, nullptr);
                InsertMenuW(m, insertPos + 1, MF_BYPOSITION | MF_POPUP, (UINT_PTR)sub, L"实用功能");
                InsertMenuW(m, insertPos + 2, MF_BYPOSITION | MF_STRING, 0x9005, L"退出桌面整理");
                InsertMenuW(m, insertPos + 3, MF_BYPOSITION | MF_STRING, 0x9007, L"重启桌面整理");
                InsertMenuW(m, insertPos + 4, MF_BYPOSITION | MF_SEPARATOR, 0, nullptr);
            }
            {
                char dbg[160];
                snprintf(dbg, sizeof(dbg), "desk menu filtered count=%d insertPos=%d", GetMenuItemCount(m), insertPos);
                LogA(dbg);
            }
        } else {
            shellOk = false;
        }
    }
    {
        char dbg[128];
        snprintf(dbg, sizeof(dbg), "desk menu shellOk=%d cohr=0x%08lX", (int)shellOk, (unsigned long)cohr);
        LogA(dbg);
    }
    bool fallback = false;
    if (!shellOk) {
        if (m) { DestroyMenu(m); m = nullptr; }
        m = CreatePopupMenu();
        fallback = true;
        AppendMenuW(m, MF_STRING, 0x9001, L"一键整理桌面");
        AppendMenuW(m, MF_STRING, 0x9002, L"新建格子");
        AppendMenuW(m, MF_STRING, 0x9006, L"新建映射文件夹…");
        AppendMenuW(m, MF_STRING | (st.hideIcons ? MF_CHECKED : 0), 0x9004, st.hideIcons ? L"显示桌面图标" : L"隐藏桌面图标");
        AppendMenuW(m, MF_SEPARATOR, 0, nullptr);
        AppendMenuW(m, MF_STRING, 0x9005, L"退出桌面整理");
        AppendMenuW(m, MF_STRING, 0x9007, L"重启桌面整理");
        AppendMenuW(m, MF_SEPARATOR, 0, nullptr);
        AppendMenuW(m, MF_STRING, 0x9101, L"刷新桌面");
        AppendMenuW(m, MF_STRING, 0x9102, L"显示设置");
        AppendMenuW(m, MF_STRING, 0x9103, L"个性化");
    }
    int cmd = 0;
    if (m) {
        SetForegroundWindow(top);
        cmd = (int)TrackPopupMenu(m, TPM_RIGHTBUTTON | TPM_RETURNCMD, pt.x, pt.y, 0, top, nullptr);
        PostMessageW(top, WM_NULL, 0, 0);
    }
    if (cmd >= 0x9000) {
        int our = 0;
        switch (cmd) {
            case 0x9001: our = 1; break;
            case 0x9002: our = 2; break;
            case 0x9004: our = 4; break;
            case 0x9005: our = 5; break;
            case 0x9006: our = 6; break;
            case 0x9007: our = 7; break;
            default: break;
        }
        if (our) {
            if (!g_msgDeskCmd) g_msgDeskCmd = RegisterWindowMessageW(L"FloatingToolsDesktopCmd");
            if (g_msgDeskCmd) PostMessageW(HWND_BROADCAST, g_msgDeskCmd, (WPARAM)our, 0);
        } else if (fallback && cmd >= 0x9100) {
            if (cmd == 0x9101) {
                DWORD_PTR res = 0;
                SendMessageTimeoutW(HWND_BROADCAST, WM_COMMAND, 0x7103, 0, SMTO_ABORTIFHUNG, 1000, &res);
            } else if (cmd == 0x9102) {
                ShellExecuteW(nullptr, L"open", L"ms-settings:display", nullptr, nullptr, SW_SHOWNORMAL);
            } else if (cmd == 0x9103) {
                ShellExecuteW(nullptr, L"open", L"ms-settings:personalization", nullptr, nullptr, SW_SHOWNORMAL);
            }
        }
    } else if (cmd > 0 && cm && shellOk) {
        CMINVOKECOMMANDINFOEX info{};
        info.cbSize = sizeof(info);
        info.fMask = CMIC_MASK_UNICODE | CMIC_MASK_PTINVOKE;
        info.hwnd = top;
        info.lpVerb = MAKEINTRESOURCEA(cmd - (int)idCmdFirst);
        info.lpVerbW = MAKEINTRESOURCEW(cmd - (int)idCmdFirst);
        info.nShow = SW_SHOWNORMAL;
        info.ptInvoke = pt;
        HRESULT ih = cm->InvokeCommand((LPCMINVOKECOMMANDINFO)&info);
        char dbg[128];
        snprintf(dbg, sizeof(dbg), "desk menu cmd=0x%X invoke hr=0x%08lX", cmd, (unsigned long)ih);
        LogA(dbg);
    }
    // 菜单必须在 InvokeCommand 之后再销毁：系统“新建”子菜单的命令依赖 HMENU 仍然有效
    if (m) DestroyMenu(m);
    if (cm) cm->Release();
    if (sv) sv->Release();
    if (sb) sb->Release();
    if (sp) sp->Release();
    if (disp) disp->Release();
    if (psw) psw->Release();
    if (didCoInit) CoUninitialize();
}

static HWND g_defWnd = nullptr;
static HWND g_lvWnd = nullptr;
static LONG_PTR g_defOld = 0;
static LONG_PTR g_lvOld = 0;

static LRESULT CALLBACK DeskWndProc(HWND h, UINT msg, WPARAM w, LPARAM l) {
    LONG_PTR old = (h == g_lvWnd) ? g_lvOld : g_defOld;
    if (msg == WM_CONTEXTMENU) {
        DeskMenuShared st{};
        bool active = ReadDeskMenuState(st) && st.enabled && st.orgEnabled && ProcessAlive(st.pid);
        {
            char dbg[128];
            snprintf(dbg, sizeof(dbg), "desk ctx h=%p active=%d l=%ld", h, (int)active, (long)l);
            LogA(dbg);
        }
        if (active && IsBlankDesktopPoint(h, l)) {
            ShowCleanDesktopMenu(h, st);
            return 0;
        }
    }
    if (old) return CallWindowProcW((WNDPROC)old, h, msg, w, l);
    return DefWindowProcW(h, msg, w, l);
}

static BOOL CALLBACK EnumDeskHostProc(HWND h, LPARAM) {
    wchar_t cls[32] = {};
    GetClassNameW(h, cls, 32);
    if (wcscmp(cls, L"WorkerW") == 0 || wcscmp(cls, L"Progman") == 0) {
        HWND def = FindWindowExW(h, nullptr, L"SHELLDLL_DefView", nullptr);
        if (def) {
            g_defOld = SetWindowLongPtrW(def, GWLP_WNDPROC, (LONG_PTR)DeskWndProc);
            g_defWnd = def;
            HWND lv = FindWindowExW(def, nullptr, L"SysListView32", nullptr);
            if (lv) {
                g_lvOld = SetWindowLongPtrW(lv, GWLP_WNDPROC, (LONG_PTR)DeskWndProc);
                g_lvWnd = lv;
            }
            char buf[192];
            snprintf(buf, sizeof(buf), "desk wndproc def=%p old=%p lv=%p old=%p err=%lu",
                     def, (void*)g_defOld, lv, (void*)g_lvOld, GetLastError());
            LogA(buf);
            if (g_defOld || g_lvOld) g_deskSubclassed = true;
        }
    }
    return TRUE;
}
static void EnsureDesktopSubclass() {
    if (g_deskSubclassed) return;
    EnumWindows(EnumDeskHostProc, 0);
    if (g_deskSubclassed) LogA("desktop context menu subclass installed");
}

// ---------- XAML shape tracking ----------
struct ShapeInfo {
    InstanceHandle handle = 0;
    wuxs::Shape shape{ nullptr };
    wuxm::Brush original{ nullptr };
    bool hasOriginal = false;
    bool modified = false;
    wuxm::Brush lastBrush{ nullptr };
    uint32_t lastSeq = 0xFFFFFFFF;
};

static winrt::com_ptr<IXamlDiagnostics> g_diag;
static std::vector<ShapeInfo> g_shapes;
static std::vector<ShapeInfo> g_borders;
static uint32_t g_lastAppliedSeq = 0xFFFFFFFF;

template<typename T>
static T FromHandle(InstanceHandle h) {
    winrt::Windows::Foundation::IInspectable obj{ nullptr };
    winrt::check_hresult(g_diag->GetIInspectableFromHandle(h, reinterpret_cast<::IInspectable**>(winrt::put_abi(obj))));
    return obj.as<T>();
}

static wux::FrameworkElement FindParent(std::wstring_view name, wux::FrameworkElement el) {
    while (el) {
        auto parent = wuxm::VisualTreeHelper::GetParent(el).try_as<wux::FrameworkElement>();
        if (!parent) return nullptr;
        if (std::wstring_view(parent.Name()) == name) return parent;
        el = parent;
    }
    return nullptr;
}

static winrt::Windows::UI::Color ToColor(uint32_t argb) {
    winrt::Windows::UI::Color c{};
    c.A = (uint8_t)((argb >> 24) & 0xFF);
    c.R = (uint8_t)((argb >> 16) & 0xFF);
    c.G = (uint8_t)((argb >> 8) & 0xFF);
    c.B = (uint8_t)(argb & 0xFF);
    return c;
}

static wuxm::Brush MakeBrush(uint32_t accent, uint32_t color) {
    auto c = ToColor(color);
    if (accent == 1) {
        c.A = 0xFF;
        wuxm::SolidColorBrush b;
        b.Color(c);
        return b;
    }
    if (accent == 2) {
        wuxm::SolidColorBrush b;
        b.Color(c);
        return b;
    }
    if (accent == 3 || accent == 4) {
        wuxm::AcrylicBrush b;
        b.BackgroundSource(wuxm::AcrylicBackgroundSource::Backdrop);
        winrt::Windows::UI::Color tc = c;
        tc.A = 0xFF;
        b.TintColor(tc);
        b.TintOpacity((double)c.A / 255.0);
        return b;
    }
    return nullptr;
}

static void RestoreShape(ShapeInfo& s) {
    if (s.modified && s.hasOriginal) {
        try { s.shape.Fill(s.original); } catch (...) {}
        s.modified = false;
        s.lastBrush = nullptr;
        s.lastSeq = 0xFFFFFFFF;
    }
}

static void ApplyAll(const SharedState& st) {
    if (st.accent == 0) {
        for (auto& s : g_shapes) RestoreShape(s);
        for (auto& s : g_borders) RestoreShape(s);
        return;
    }
    const bool hideBorder = (st.accent == 2 && ((st.color >> 24) & 0xFF) == 0);
    int applied = 0;
    for (auto& s : g_shapes) {
        try {
            if (!s.hasOriginal) {
                auto cur = s.shape.Fill();
                if (cur) { s.original = cur; s.hasOriginal = true; }
                else continue;
            }
            auto cur = s.shape.Fill();
            bool same = s.lastSeq == st.seq && s.lastBrush && cur && winrt::get_unknown(cur) == winrt::get_unknown(s.lastBrush);
            if (!same) {
                auto brush = MakeBrush(st.accent, st.color);
                if (!brush) continue;
                s.shape.Fill(brush);
                s.lastBrush = brush;
                s.lastSeq = st.seq;
                s.modified = true;
                EnsureTaskbarSubclass();
                applied++;
            }
        } catch (winrt::hresult_error const& e) {
            static DWORD lastErr = 0;
            DWORD now = GetTickCount();
            if (now - lastErr > 2000) { lastErr = now; LogHr("shape apply error", e.code()); }
        } catch (...) {}
    }
    for (auto& s : g_borders) {
        try {
            if (!hideBorder) { RestoreShape(s); continue; }
            if (!s.hasOriginal) {
                auto cur = s.shape.Fill();
                if (cur) { s.original = cur; s.hasOriginal = true; }
                else continue;
            }
            auto cur = s.shape.Fill();
            bool same = s.lastSeq == st.seq && s.lastBrush && cur && winrt::get_unknown(cur) == winrt::get_unknown(s.lastBrush);
            if (!same) {
                wuxm::SolidColorBrush b;
                b.Opacity(0.0);
                s.shape.Fill(b);
                s.lastBrush = b;
                s.lastSeq = st.seq;
                s.modified = true;
                applied++;
            }
        } catch (winrt::hresult_error const& e) {
            static DWORD lastErr = 0;
            DWORD now = GetTickCount();
            if (now - lastErr > 2000) { lastErr = now; LogHr("border apply error", e.code()); }
        } catch (...) {}
    }
    if (applied) {
        char buf[160];
        snprintf(buf, sizeof(buf), "applied accent=%u color=%08X hideBorder=%d fills=%zu borders=%zu", st.accent, st.color, (int)hideBorder, g_shapes.size(), g_borders.size());
        LogA(buf);
    }
}

static void Tick() {
    SharedState st{};
    if (!ReadShared(st)) return;
    if (st.pid && !ProcessAlive(st.pid)) {
        st.accent = 0;
    }
    if (st.seq != g_lastAppliedSeq) {
        g_lastAppliedSeq = st.seq;
        char buf[96];
        snprintf(buf, sizeof(buf), "state seq=%u accent=%u color=%08X shapes=%zu", st.seq, st.accent, st.color, g_shapes.size());
        LogA(buf);
    }
    // DispatcherQueueTimer 可能跑在与任务栏 XAML 对象不同的线程上；
    // 统一把应用动作投递到任务栏窗口线程（WM_FT_APPLY），避免 RPC_E_WRONG_THREAD。
    if (g_taskbarWnd && IsWindow(g_taskbarWnd)) {
        PostMessageW(g_taskbarWnd, WM_FT_APPLY, 0, 0);
        return;
    }
    ApplyAll(st);
}

static DWORD WINAPI TickThreadProc(LPVOID) {
    HANDLE ev = nullptr;
    for (;;) {
        if (!ev) {
            ev = OpenEventW(SYNCHRONIZE, FALSE, L"Local\\FloatingToolsTaskbarEvent");
        }
        if (ev) {
            WaitForSingleObject(ev, 100); // 主程序 SetEvent 立即唤醒；100ms 仅作兜底
        } else {
            Sleep(100);
        }
        EnsureDesktopSubclass();
        Tick();
    }
    return 0;
}

static void EnsureTimer() {
    static LONG started = 0;
    if (InterlockedCompareExchange(&started, 1, 0) != 0) return;
    HANDLE th = CreateThread(nullptr, 0, TickThreadProc, nullptr, 0, nullptr);
    if (th) CloseHandle(th);
    LogA("tick thread started");
}

static void RegisterShape(InstanceHandle handle, bool border) {
    auto& list = border ? g_borders : g_shapes;
    for (auto& s : list) if (s.handle == handle) return;
    ShapeInfo info;
    info.handle = handle;
    info.shape = FromHandle<wuxs::Shape>(handle);
    try {
        auto f = info.shape.Fill();
        if (f) { info.original = f; info.hasOriginal = true; }
    } catch (...) {}
    list.push_back(info);
    char buf[128];
    snprintf(buf, sizeof(buf), "registered %s handle=%llu original=%d total=%zu", border ? "border" : "fill", (unsigned long long)handle, (int)info.hasOriginal, list.size());
    LogA(buf);
    SharedState st{};
    if (ReadShared(st)) ApplyAll(st);
}

struct VisualTreeWatcher : winrt::implements<VisualTreeWatcher, IVisualTreeServiceCallback2> {
    HRESULT STDMETHODCALLTYPE OnVisualTreeChange(ParentChildRelation relation, VisualElement element, VisualMutationType mutationType) noexcept override {
        try {
            EnsureTimer();
            if (mutationType == Remove) {
                for (auto it = g_shapes.begin(); it != g_shapes.end(); ++it) {
                    if (it->handle == element.Handle) { g_shapes.erase(it); LogA("removed fill"); break; }
                }
                for (auto it = g_borders.begin(); it != g_borders.end(); ++it) {
                    if (it->handle == element.Handle) { g_borders.erase(it); LogA("removed border"); break; }
                }
                return S_OK;
            }
            if (mutationType == Add && element.Type && element.Name) {
                std::wstring_view type(element.Type, SysStringLen(element.Type));
                if (type == L"Windows.UI.Xaml.Shapes.Rectangle") {
                    std::wstring_view name(element.Name, SysStringLen(element.Name));
                    if (name == L"BackgroundFill" || name == L"BackgroundStroke") {
                        auto parent = FromHandle<wux::FrameworkElement>(relation.Parent);
                        if (FindParent(L"TaskbarFrame", parent)) {
                            RegisterShape(element.Handle, name == L"BackgroundStroke");
                        }
                    }
                }
            }
        } catch (winrt::hresult_error const& e) {
            LogHr("OnVisualTreeChange", e.code());
        } catch (...) {
            LogA("OnVisualTreeChange unknown error");
        }
        return S_OK;
    }
    HRESULT STDMETHODCALLTYPE OnElementStateChanged(InstanceHandle, VisualElementState, LPCWSTR) noexcept override {
        return S_OK;
    }
};

static winrt::com_ptr<VisualTreeWatcher> g_watcher;

struct TAPSite : winrt::implements<TAPSite, IObjectWithSite> {
    winrt::com_ptr<IUnknown> site;
    HRESULT STDMETHODCALLTYPE SetSite(IUnknown* pUnkSite) override {
        try {
            LogA("SetSite called");
            site.copy_from(pUnkSite);
            if (site) {
                g_diag = site.as<IXamlDiagnostics>();
                EnsureTimer();
                g_watcher = winrt::make_self<VisualTreeWatcher>();
                auto service = g_diag.as<IVisualTreeService3>();
                auto watcher = g_watcher;
                std::thread([service, watcher]() mutable {
                    HRESULT hr = service->AdviseVisualTreeChange(watcher.get());
                    LogHr("AdviseVisualTreeChange", hr);
                }).detach();
            }
            return S_OK;
        } catch (winrt::hresult_error const& e) {
            LogHr("SetSite error", e.code());
            return e.code();
        } catch (...) {
            return E_FAIL;
        }
    }
    HRESULT STDMETHODCALLTYPE GetSite(REFIID riid, void** ppvSite) noexcept override {
        if (!ppvSite) return E_POINTER;
        if (site) return site->QueryInterface(riid, ppvSite);
        *ppvSite = nullptr;
        return E_FAIL;
    }
};

struct SiteFactory : winrt::implements<SiteFactory, IClassFactory> {
    HRESULT STDMETHODCALLTYPE CreateInstance(IUnknown* outer, REFIID riid, void** ppv) noexcept override {
        LogA("SiteFactory::CreateInstance");
        if (outer) return CLASS_E_NOAGGREGATION;
        try {
            auto obj = winrt::make<TAPSite>();
            HRESULT hr = obj.as(riid, ppv);
            LogHr("CreateInstance ->", hr);
            return hr;
        } catch (winrt::hresult_error const& e) {
            LogHr("CreateInstance error", e.code());
            return e.code();
        } catch (...) {
            return E_FAIL;
        }
    }
    HRESULT STDMETHODCALLTYPE LockServer(BOOL lock) noexcept override {
        if (lock) ++winrt::get_module_lock(); else --winrt::get_module_lock();
        return S_OK;
    }
};

extern "C" HRESULT STDAPICALLTYPE DllGetClassObject(REFCLSID rclsid, REFIID riid, LPVOID* ppv) {
    LogA("DllGetClassObject called");
    if (!ppv) return E_POINTER;
    *ppv = nullptr;
    if (rclsid != CLSID_FtTapSite) return CLASS_E_CLASSNOTAVAILABLE;
    try {
        auto factory = winrt::make_self<SiteFactory>();
        HRESULT hr = factory.as(riid, ppv);
        LogHr("DllGetClassObject ->", hr);
        return hr;
    } catch (winrt::hresult_error const& e) {
        LogHr("DllGetClassObject error", e.code());
        return e.code();
    } catch (...) {
        return E_FAIL;
    }
}

extern "C" HRESULT STDAPICALLTYPE DllCanUnloadNow() {
    return S_FALSE;
}

using PFN_IXDE = HRESULT(STDAPICALLTYPE*)(LPCWSTR, DWORD, LPCWSTR, LPCWSTR, CLSID, LPCWSTR);

static DWORD WINAPI InstallThread(LPVOID) {
    LogA("install thread start");
    wchar_t dllPath[MAX_PATH];
    DWORD len = GetModuleFileNameW(g_hinst, dllPath, MAX_PATH);
    if (!len) { LogA("GetModuleFileName failed"); return 0; }
    HMODULE wux = LoadLibraryExW(L"Windows.UI.Xaml.dll", nullptr, LOAD_LIBRARY_SEARCH_SYSTEM32);
    if (!wux) { LogA("load Windows.UI.Xaml.dll failed"); return 0; }
    auto ixde = (PFN_IXDE)(void*)GetProcAddress(wux, "InitializeXamlDiagnosticsEx");
    if (!ixde) { LogA("GetProcAddress InitializeXamlDiagnosticsEx failed"); return 0; }
    {
        FILETIME ct{}, et{}, kt{}, ut{};
        if (GetProcessTimes(GetCurrentProcess(), &ct, &et, &kt, &ut)) {
            ULARGE_INTEGER c, now;
            c.LowPart = ct.dwLowDateTime; c.HighPart = ct.dwHighDateTime;
            FILETIME ftNow{};
            GetSystemTimeAsFileTime(&ftNow);
            now.LowPart = ftNow.dwLowDateTime; now.HighPart = ftNow.dwHighDateTime;
            unsigned long long ageMs = (now.QuadPart - c.QuadPart) / 10000ULL;
            if (ageMs < 4500ULL) {
                Sleep((DWORD)(4500ULL - ageMs));
                LogA("waited for explorer/XAML warmup");
            }
        }
    }
    for (int attempt = 1; attempt <= 60; ++attempt) {
        wchar_t conn[64];
        swprintf(conn, 64, L"VisualDiagConnection%d", attempt);
        HRESULT hr = E_FAIL;
        std::thread t([&]() {
            hr = ixde(conn, GetCurrentProcessId(), nullptr, dllPath, CLSID_FtTapSite, nullptr);
        });
        t.join();
        EnsureDesktopSubclass();
        char buf[128];
        snprintf(buf, sizeof(buf), "InitializeXamlDiagnosticsEx attempt=%d hr=0x%08lX", attempt, (unsigned long)hr);
        LogA(buf);
        if (SUCCEEDED(hr)) return 0;
        Sleep(500);
    }
    return 0;
}

BOOL WINAPI DllMain(HINSTANCE inst, DWORD reason, LPVOID) {
    if (reason == DLL_PROCESS_ATTACH) {
        g_hinst = inst;
        DisableThreadLibraryCalls(inst);
        wchar_t exe[MAX_PATH];
        DWORD n = GetModuleFileNameW(nullptr, exe, MAX_PATH);
        std::wstring path(exe, n);
        auto slash = path.find_last_of(L"\\/");
        std::wstring name = slash == std::wstring::npos ? path : path.substr(slash + 1);
        if (_wcsicmp(name.c_str(), L"explorer.exe") == 0) {
            LogA("loaded in explorer");
            HANDLE th = CreateThread(nullptr, 0, InstallThread, nullptr, 0, nullptr);
            if (th) CloseHandle(th);
        } else {
            LogA("loaded outside explorer");
        }
    }
    return TRUE;
}
