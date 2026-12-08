// audio-convert — фоновый сервис конвертации (CTRL+ЛКМ по .m4a/.ogg/.aac в
// Проводнике → всплывающее окошко выбора формата → ffmpeg в той же папке).
//
// Этап 2 (задача §4.3 из CURRENT_STATE.md):
//   (а) распознавание CTRL+ЛКМ в low-level hook (WH_MOUSE_LL + GetAsyncKeyState);
//   (б) определение элемента под курсором через UIA (чистый COM FFI, без crate `windows`);
//   (в) проверка расширения .m4a/.ogg/.aac.
//
// Этап 3 (задача §4.4): всплывающее полупрозрачное окошко выбора формата
//   («Конвертировать в FLAC» / «Конвертировать в MP3» / «Отмена») и запуск
//   ffmpeg; путь к файлу определяется через Shell COM powershell-хелпером,
//   т.к. UIA Name может не содержать расширения.
//
// GUID и порядок виртуальных таблиц сверены по исходникам crate windows 0.101.0
// из локального кэша cargo (src/Windows/Win32/UI/Accessibility/mod.rs и
// System/Variant/mod.rs). Сам crate `windows` в проекте НЕ используется.
//
// Сборка: cargo +stable-x86_64-pc-windows-gnu build --release
// Режимы запуска:
//   (без аргументов) — фоновый сервис;
//   --smoke          — самотест хуков (этап 1);
//   --ua-probe       — проверка UIA на окне Проводника (открыть Проводник заранее).

#![allow(dead_code, non_snake_case)]
// Сервис работает в фоне без консоли («как обычная программа»); отладочные
// режимы переподключаются к консоли родителя (см. attach_parent_console).
#![windows_subsystem = "windows"]

use std::ffi::c_void;
use std::io::Write;
use std::ptr;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicIsize, Ordering};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

type HWND = *mut c_void;
type HMODULE = *mut c_void;
type HHOOK = *mut c_void;
type HANDLE = *mut c_void;
type LRESULT = isize;
type WPARAM = usize;
type LPARAM = isize;
type BOOL = i32;
type HRESULT = i32;

const WH_KEYBOARD_LL: i32 = 13;
const WH_MOUSE_LL: i32 = 14;
const PM_REMOVE: u32 = 0x0001;
const WM_QUIT: u32 = 0x0012;
const WM_LBUTTONDOWN: u32 = 0x0201;
const WM_LBUTTONUP: u32 = 0x0202;
const WM_LBUTTONDBLCLK: u32 = 0x0203;
const VK_CONTROL: i32 = 0x11;
const KEY_DOWN_BIT: u16 = 0x8000;

const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;
const CLSCTX_INPROC_SERVER: u32 = 0x1;
const COINIT_APARTMENTTHREADED: u32 = 0x2;

// UIA: идентификаторы свойств и типов управления.
const UIA_CONTROLTYPE_PROPERTY: i32 = 30003;
const UIA_NAME_PROPERTY: i32 = 30005;
const UIA_LIST_ITEM: i32 = 50007;
const UIA_TEXT: i32 = 50020;
const UIA_DATA_ITEM: i32 = 50029;

// VARIANT: VT_*
const VT_EMPTY: i16 = 0;
const VT_I4: i16 = 3;
const VT_BSTR: i16 = 8;

// Константы всплывающего окна (этап 3, §4.4):
const WS_POPUP: u32 = 0x8000_0000;
const WS_VISIBLE: u32 = 0x1000_0000;
const WS_EX_LAYERED: u32 = 0x0008_0000;
const WS_EX_TOPMOST: u32 = 0x0000_0008;
const WS_EX_TOOLWINDOW: u32 = 0x0000_0080;
const WM_DESTROY: u32 = 0x0002;
const WM_CLOSE: u32 = 0x0010;
const WM_ERASEBKGND: u32 = 0x0014;
const WM_PAINT: u32 = 0x000F;
const WM_KEYDOWN: u32 = 0x0100;
const WM_MOUSEMOVE: u32 = 0x0200;
const WM_APP_REFRESH: u32 = 0x8001;
const VK_ESCAPE: i32 = 0x1B;
// Глобальный хоткей выхода из сервиса (задача: трей на 26H2 иконку не рисует,
// пункт меню «Выход» недоступен — добавляем клавишу Ctrl+Alt+Q).
const WM_HOTKEY: u32 = 0x0312;
const MOD_ALT: u32 = 0x0001;
const MOD_CONTROL: u32 = 0x0002;
const VK_Q: u32 = 0x51;
const HOTKEY_EXIT_ID: i32 = 0xA11C;
const LWA_ALPHA: u32 = 0x02;
const LWA_COLORKEY: u32 = 0x01;
const SPI_GETWORKAREA: u32 = 0x0030;
const DT_CENTER: u32 = 0x0000_0001;
const DT_LEFT: u32 = 0x0000_0000;
const DT_VCENTER: u32 = 0x0000_0004;
const DT_WORDBREAK: u32 = 0x0000_0010;
const DT_SINGLELINE: u32 = 0x0000_0020;
const DT_END_ELLIPSIS: u32 = 0x0000_0008;
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
// UI «Корона» (вариант 2, финал): только золотой круг — левая половина FLAC,
// правая MP3, без панели/текста. Прозрачность — LWA_ALPHA+LWA_COLORKEY.
const COLORREF_KEY: u32 = 0x00FF_00FF; // RGB(255,0,255) — ключевый цвет фона
const COLORREF_BORDER: u32 = 0x0019_7396; // разделитель половин RGB(150,115,25)
const COLORREF_TEXT: u32 = 0x00FF_FFFF;
const POPUP_W: i32 = 132;
const POPUP_H: i32 = 132;
// Кнопка-центр: один круг, левая половина — FLAC, правая — MP3.
const BTN_CX: i32 = 66;
const BTN_CY: i32 = 66;
const BTN_R: i32 = 62;

// Константы трея (этап 4):
const WM_RBUTTONUP: u32 = 0x0205;
const WM_RBUTTONDOWN: u32 = 0x0204;
const NIM_ADD: u32 = 0;
const NIM_DELETE: u32 = 2;
const NIF_MESSAGE: u32 = 1;
const NIF_ICON: u32 = 2;
const NIF_TIP: u32 = 4;
const MF_STRING: u32 = 0;
const TPM_RETURNCMD: u32 = 0x0100;
const TRAY_CALLBACK: u32 = 0x8002; // WM_APP+2 — сообщение в окно трея

// GUID (сверены по windows-0.101.0, Win32/UI/Accessibility/mod.rs):
#[repr(C)]
#[derive(Copy, Clone)]
struct GUID {
    d1: u32,
    d2: u16,
    d3: u16,
    d4: [u8; 8],
}

// NOTIFYICONDATAW для x64 (layout сверен по windows-0.101.0,
// Win32/UI/Shell/mod.rs, repr(C)): размер = 976 байт.
#[repr(C)]
struct NOTIFYICONDATAW {
    cb_size: u32,
    _pad0: u32,
    h_wnd: *mut c_void,
    u_id: u32,
    u_flags: u32,
    u_callback_message: u32,
    _pad1: u32,
    h_icon: *mut c_void,
    sz_tip: [u16; 128],
    dw_state: u32,
    dw_state_mask: u32,
    sz_info: [u16; 256],
    u_version_or_timeout: u32,
    sz_info_title: [u16; 64],
    dw_info_flags: u32,
    guid_item: GUID,
    h_balloon_icon: *mut c_void,
}

const CLSID_CUIAUTOMATION: GUID = GUID {
    d1: 0xff48_dba4,
    d2: 0x60ef,
    d3: 0x4201,
    d4: [0xaa, 0x87, 0x54, 0x10, 0x3e, 0xef, 0x59, 0x4e],
};
const IID_IUIAUTOMATION: GUID = GUID {
    d1: 0x30cb_e57d,
    d2: 0xd9d0,
    d3: 0x452a,
    d4: [0xab, 0x13, 0x7a, 0xc5, 0xac, 0x48, 0x25, 0xee],
};

#[repr(C)]
#[derive(Copy, Clone)]
struct POINT {
    x: i32,
    y: i32,
}

#[repr(C)]
#[derive(Copy, Clone)]
struct RECT {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

#[repr(C)]
#[derive(Copy, Clone)]
struct MSG {
    hwnd: HWND,
    message: u32,
    wParam: WPARAM,
    lParam: LPARAM,
    time: u32,
    pt: POINT,
}

#[repr(C)]
#[derive(Copy, Clone)]
struct MSLLHOOKSTRUCT {
    pt: POINT,
    mouseData: u32,
    flags: u32,
    time: u32,
    dwExtraInfo: usize,
}

// VARIANT из Win32 (layout сверен с windows-0.101.0, System/Variant/mod.rs):
// vt:i16 + три reserved u16, затем union со смещения 8.
#[repr(C)]
#[derive(Copy, Clone)]
union VARIANT_DATA {
    i4: i32,
    bool_val: i16,
    bstr: *mut u16,
    pad: [u8; 16],
}

#[repr(C)]
#[derive(Copy, Clone)]
struct VARIANT {
    vt: i16,
    reserved: [u16; 3],
    data: VARIANT_DATA,
}

impl VARIANT {
    fn empty() -> Self {
        VARIANT {
            vt: VT_EMPTY,
            reserved: [0; 3],
            data: VARIANT_DATA { i4: 0 },
        }
    }
}

// Класс окна всплывающего окошка (этап 3).
// Порядок полей — как в Win32 WNDCLASSEXW: после hInstance идёт hIcon,
// затем hCursor (не путать с WNDCLASSEX!).
#[repr(C)]
struct WNDCLASSEXW {
    cb_size: u32,
    style: u32,
    lpfn_wnd_proc: Option<
        unsafe extern "system" fn(hWnd: HWND, msg: u32, wParam: WPARAM, lParam: LPARAM) -> LRESULT,
    >,
    cb_cls_extra: i32,
    cb_wnd_extra: i32,
    h_instance: HMODULE,
    h_icon: *mut c_void,
    h_cursor: *mut c_void,
    h_brush_background: *mut c_void,
    lpsz_menu_name: *const u16,
    lpsz_class_name: *const u16,
    h_icon_sm: *mut c_void,
}

// Состояние окошка и конвертации (между главным циклом и потоком ffmpeg):
static POPUP_HWND: AtomicIsize = AtomicIsize::new(0);
static POPUP_TITLE: Mutex<String> = Mutex::new(String::new());
static POPUP_STATUS: Mutex<String> = Mutex::new(String::new());
static POPUP_HOVER: AtomicI32 = AtomicI32::new(-1);
static POPUP_PRESS: AtomicI32 = AtomicI32::new(-1); // какая половина нажата (-1 — нет)
static POPUP_CLASS_OK: AtomicBool = AtomicBool::new(false);
static CONVERTING: AtomicBool = AtomicBool::new(false);
// HWND окна Проводника, в котором зафиксирован жест (нужен Shell COM-хелперу):
static GESTURE_HWND: AtomicIsize = AtomicIsize::new(0);

type HookProc = Option<unsafe extern "system" fn(i32, WPARAM, LPARAM) -> LRESULT>;

#[link(name = "kernel32")]
extern "system" {
    fn GetTickCount64() -> u64;
    fn Sleep(dwMilliseconds: u32);
    fn OpenProcess(dwDesiredAccess: u32, bInheritHandle: BOOL, dwProcessId: u32) -> HANDLE;
    fn CloseHandle(hObject: HANDLE) -> BOOL;
    fn QueryFullProcessImageNameW(
        hProcess: HANDLE,
        dwFlags: u32,
        lpExeName: *mut u16,
        lpdwSize: *mut u32,
    ) -> BOOL;
    fn GetModuleHandleW(lpModuleName: *const u16) -> HMODULE;
    fn CreateMutexW(lpMutexAttributes: *const c_void, bInitialOwner: BOOL, lpName: *const u16) -> HANDLE;
    fn GetLastError() -> u32;
    fn AttachConsole(dwProcessId: u32) -> BOOL;
    fn GetStdHandle(nStdHandle: u32) -> HANDLE;
    fn SetStdHandle(nStdHandle: u32, hConsoleOutput: HANDLE) -> BOOL;
    fn CreateFileW(
        lpFileName: *const u16,
        dwDesiredAccess: u32,
        dwShareMode: u32,
        lpSecurityAttributes: *const c_void,
        dwCreationDisposition: u32,
        dwFlagsAndAttributes: u32,
        hTemplateFile: HANDLE,
    ) -> HANDLE;
}

type HKEY = *mut c_void;

#[link(name = "advapi32")]
extern "system" {
    fn RegCreateKeyExW(
        hKey: HKEY,
        lpSubKey: *const u16,
        Reserved: u32,
        lpClass: *mut u16,
        dwOptions: u32,
        samDesired: u32,
        lpSecurityAttributes: *const c_void,
        phkResult: *mut HKEY,
        lpdwDisposition: *mut u32,
    ) -> i32;
    fn RegSetValueExW(
        hKey: HKEY,
        lpValueName: *const u16,
        Reserved: u32,
        dwType: u32,
        lpData: *const u8,
        cbData: u32,
    ) -> i32;
    fn RegCloseKey(hKey: HKEY) -> i32;
}

#[link(name = "user32")]
extern "system" {
    fn SetWindowsHookExW(
        idHook: i32,
        lpfn: HookProc,
        hMod: HMODULE,
        dwThreadId: u32,
    ) -> HHOOK;
    fn UnhookWindowsHookEx(hhk: HHOOK) -> BOOL;
    fn CallNextHookEx(hhk: HHOOK, nCode: i32, wParam: WPARAM, lParam: LPARAM) -> LRESULT;
    fn PeekMessageW(
        lpMsg: *mut MSG,
        hWnd: HWND,
        wMsgFilterMin: u32,
        wMsgFilterMax: u32,
        wRemoveMsg: u32,
    ) -> BOOL;
    fn TranslateMessage(lpMsg: *const MSG) -> BOOL;
    fn DispatchMessageW(lpMsg: *const MSG) -> LRESULT;
    fn PostQuitMessage(nCode: i32);
    fn RegisterHotKey(hWnd: HWND, id: i32, fsModifiers: u32, vk: u32) -> BOOL;
    fn UnregisterHotKey(hWnd: HWND, id: i32) -> BOOL;
    fn GetForegroundWindow() -> HWND;
    fn GetWindowThreadProcessId(hWnd: HWND, lpdwProcessId: *mut u32) -> u32;
    fn GetAsyncKeyState(vKey: i32) -> i16;
    fn FindWindowW(lpClassName: *const u16, lpWindowName: *const u16) -> HWND;
    fn GetWindowRect(hWnd: HWND, lpRect: *mut RECT) -> BOOL;
    fn GetCursorPos(lpPoint: *mut POINT) -> BOOL;
    // --- окна (этап 3) ---
    fn RegisterClassExW(lpwcx: *const WNDCLASSEXW) -> u16;
    fn CreateWindowExW(
        ex_style: u32,
        class_name: *const u16,
        window_name: *const u16,
        style: u32,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        parent: HWND,
        menu: *mut c_void,
        h_instance: HMODULE,
        param: *mut c_void,
    ) -> HWND;
    fn DestroyWindow(hWnd: HWND) -> BOOL;
    fn SetForegroundWindow(hWnd: HWND) -> BOOL;
    fn SetLayeredWindowAttributes(hWnd: HWND, cr_key: u32, b_alpha: u8, flags: u32) -> BOOL;
    fn PostMessageW(hWnd: HWND, msg: u32, wParam: WPARAM, lParam: LPARAM) -> BOOL;
    fn SystemParametersInfoW(action: u32, param: u32, pv: *mut c_void, win_ini: u32) -> BOOL;
    fn InvalidateRect(hWnd: HWND, rect: *mut RECT, erase: BOOL) -> BOOL;
    fn ValidateRect(hWnd: HWND, rect: *mut RECT) -> BOOL;
    fn DefWindowProcW(hWnd: HWND, msg: u32, wParam: WPARAM, lParam: LPARAM) -> LRESULT;
    fn EnumWindows(lpEnumFunc: Option<unsafe extern "system" fn(hWnd: HWND, lParam: isize) -> BOOL>, lParam: isize) -> BOOL;
    fn GetClassNameW(hWnd: HWND, lpClassName: *mut u16, nMaxCount: i32) -> i32;
    fn GetWindowTextW(hWnd: HWND, lpString: *mut u16, nMaxCount: i32) -> i32;
    // --- трей (этап 4) ---
    fn CreateIcon(
        h_instance: HMODULE,
        n_width: i32,
        n_height: i32,
        c_planes: u32,
        c_bits_per_pel: u32,
        pv_and_bits: *const u8,
        pv_xor_bits: *const u8,
    ) -> *mut c_void;
    fn DestroyIcon(h_icon: *mut c_void) -> BOOL;
    fn CreatePopupMenu() -> *mut c_void;
    fn AppendMenuW(
        h_menu: *mut c_void,
        u_flags: u32,
        u_id_item: usize,
        u_string: *const u16,
    ) -> BOOL;
    fn TrackPopupMenu(
        h_menu: *mut c_void,
        u_flags: u32,
        x: i32,
        y: i32,
        n_pos: i32,
        h_wnd: HWND,
        rc: *const RECT,
    ) -> i32;
    fn DestroyMenu(h_menu: *mut c_void) -> BOOL;
    fn GetIconInfo(h_icon: *mut c_void, icon_info: *mut ICONINFO) -> BOOL;
    fn LoadIconW(h_instance: HMODULE, icon_name: *mut c_void) -> *mut c_void;
}

#[repr(C)]
struct ICONINFO {
    f_icon: i32,
    x_hotspot: u32,
    y_hotspot: u32,
    hbm_mask: *mut c_void,
    hbm_color: *mut c_void,
}

#[link(name = "shell32")]
extern "system" {
    fn Shell_NotifyIconW(dw_message: u32, lp_data: *const NOTIFYICONDATAW) -> BOOL;
    fn SetCurrentProcessExplicitAppUserModelID(pwsz_app_id: *const u16) -> HRESULT;
}

#[link(name = "gdi32")]
extern "system" {
    fn CreateFontW(
        height: i32,
        width: i32,
        escapement: i32,
        orientation: i32,
        weight: u32,
        italic: u8,
        underline: u8,
        strikeout: u8,
        charset: u8,
        out_precision: u8,
        clip_precision: u8,
        quality: u8,
        pitch_and_family: u8,
        face_name: *const u16,
    ) -> *mut c_void;
    fn SelectObject(hdc: *mut c_void, obj: *mut c_void) -> *mut c_void;
    fn DeleteObject(obj: *mut c_void) -> BOOL;
    fn DeleteDC(hdc: *mut c_void) -> BOOL;
    fn CreateSolidBrush(color: u32) -> *mut c_void;
    fn FillRect(hdc: *mut c_void, rect: *mut RECT, brush: *mut c_void) -> BOOL;
    fn DrawTextW(
        hdc: *mut c_void,
        text: *const u16,
        cch: i32,
        rect: *mut RECT,
        format: u32,
    ) -> i32;
    fn SetTextColor(hdc: *mut c_void, color: u32) -> u32;
    fn SetBkMode(hdc: *mut c_void, mode: i32) -> i32;
    fn GetDC(hWnd: HWND) -> *mut c_void;
    fn ReleaseDC(hWnd: HWND, hdc: *mut c_void) -> i32;
    fn RoundRect(
        hdc: *mut c_void,
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
        ellipse_width: i32,
        ellipse_height: i32,
    ) -> BOOL;
    fn CreatePen(style: u32, width: i32, color: u32) -> *mut c_void;
    fn GetStockObject(index: i32) -> *mut c_void;
    fn Pie(hdc: *mut c_void, rect: *const RECT, start_angle: i32, end_angle: i32) -> BOOL; // не используется: полукруги рисуются кругом+маской
    fn Ellipse(hdc: *mut c_void, left: i32, top: i32, right: i32, bottom: i32) -> BOOL;
    // Двойная буферизация WM_PAINT: рисуем в оффскрин-DC, одним BitBlt —
    // без моргания при перерисовке (layered-окно показывает DC вживую).
    fn CreateCompatibleDC(hdc: *mut c_void) -> *mut c_void;
    fn CreateCompatibleBitmap(hdc: *mut c_void, width: i32, height: i32) -> *mut c_void;
    fn BitBlt(
        dest: *mut c_void,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        src: *mut c_void,
        srcx: i32,
        srcy: i32,
        rop: u32,
    ) -> BOOL;
}

#[link(name = "ole32")]
extern "system" {
    fn CoInitializeEx(lpvReserved: *mut c_void, dwCoInit: u32) -> HRESULT;
    fn CoUninitialize();
    fn CoCreateInstance(
        rclsid: *const GUID,
        pUnkOuter: *mut c_void,
        dwClsContext: u32,
        riid: *const GUID,
        ppv: *mut *mut c_void,
    ) -> HRESULT;
}

#[link(name = "oleaut32")]
extern "system" {
    fn SysStringLen(pBstr: *const u16) -> u32;
    fn VariantClear(pvararg: *mut VARIANT) -> HRESULT;
}

// --- Vtable (порядок слотов после QueryInterface/AddRef/Release сверен
// с windows-0.101.0: ElementFromPoint — 7-й слот IUIAutomation,
// ControlViewWalker — 14-й слот IUIAutomation,
// GetParentElement — 3-й слот IUIAutomationTreeWalker,
// GetCurrentPropertyValue — 10-й слот IUIAutomationElement) ---

#[repr(C)]
struct IUIAutomationVtbl {
    query_interface: unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> HRESULT,
    add_ref: unsafe extern "system" fn(*mut c_void) -> u32,
    release: unsafe extern "system" fn(*mut c_void) -> u32,
    compare_elements: usize,          // 3
    compare_runtime_ids: usize,       // 4
    get_root_element: usize,          // 5
    element_from_handle: usize,       // 6
    element_from_point: unsafe extern "system" fn(*mut c_void, POINT, *mut *mut c_void) -> HRESULT, // 7
    get_focused_element: usize,              // 8
    get_root_element_build_cache: usize,     // 9
    element_from_handle_build_cache: usize,  // 10
    element_from_point_build_cache: usize,   // 11
    get_focused_element_build_cache: usize,  // 12
    create_tree_walker: usize,               // 13
    control_view_walker: unsafe extern "system" fn(*mut c_void, *mut *mut c_void) -> HRESULT, // 14
}

// IUIAutomationTreeWalker: нужен только GetParentElement (движение вверх
// по дереву — для поиска строки списка, см. detect_audio_element).
#[repr(C)]
struct IUIAutomationTreeWalkerVtbl {
    query_interface: unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> HRESULT,
    add_ref: unsafe extern "system" fn(*mut c_void) -> u32,
    release: unsafe extern "system" fn(*mut c_void) -> u32,
    get_parent_element: unsafe extern "system" fn(*mut c_void, *mut c_void, *mut *mut c_void) -> HRESULT, // 3
}

#[repr(C)]
struct IUIAutomationElementVtbl {
    query_interface: unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> HRESULT,
    add_ref: unsafe extern "system" fn(*mut c_void) -> u32,
    release: unsafe extern "system" fn(*mut c_void) -> u32,
    set_focus: usize,                 // 3
    get_runtime_id: usize,            // 4
    find_first: usize,                // 5
    find_all: usize,                  // 6
    find_first_build_cache: usize,    // 7
    find_all_build_cache: usize,      // 8
    build_updated_cache: usize,       // 9
    get_current_property_value:
        unsafe extern "system" fn(*mut c_void, i32, *mut VARIANT) -> HRESULT, // 10
}

// Жест (CTRL+ЛКМ), зафиксированный в hook-е, обрабатывается в главном цикле:
// тяжёлые UIA-вызовы нельзя делать внутри callback'а hook'а (таймаут ~300 мс).
static PENDING: AtomicBool = AtomicBool::new(false);
static PENDING_X: AtomicI32 = AtomicI32::new(0);
static PENDING_Y: AtomicI32 = AtomicI32::new(0);

fn log_line(s: &str) {
    let t = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let line = format!("[{t}] {s}");
    println!("{line}");
    let _ = std::io::stdout().flush();
    // Дублируем в лог рядом с exe — сервис работает в фоне, консоль не видна.
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            if let Ok(mut f) = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(dir.join("audio-convert.log"))
            {
                let _ = writeln!(f, "{line}");
            }
        }
    }
}

fn ctrl_pressed() -> bool {
    unsafe { (GetAsyncKeyState(VK_CONTROL) as u16 & KEY_DOWN_BIT) != 0 }
}

fn foreground_process_is_explorer() -> bool {
    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.is_null() {
            return false;
        }
        let mut pid: u32 = 0;
        GetWindowThreadProcessId(hwnd, &mut pid);
        if pid == 0 {
            return false;
        }
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if h.is_null() {
            return false;
        }
        let mut buf = [0u16; 1024];
        let mut len: u32 = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(h, 0, buf.as_mut_ptr(), &mut len);
        CloseHandle(h);
        if ok == 0 || len == 0 {
            return false;
        }
        let path = String::from_utf16_lossy(&buf[..len as usize]);
        path.to_lowercase().ends_with("explorer.exe")
    }
}

fn control_type_name(ct: i32) -> &'static str {
    match ct {
        UIA_LIST_ITEM => "ListItem",
        UIA_TEXT => "Text",
        UIA_DATA_ITEM => "DataItem",
        _ => "другой",
    }
}

// (в) Проверка расширения имени файла.
// UIA отдаёт имя как его видит Проводник; если в системе включено
// «скрывать расширения для известных типов», имя придёт без расширения.
// В таком случае полный путь уточняется при конвертации (§4.4, convert_job)
// через Shell COM-хелпер (выделенный элемент окна Проводника).
fn audio_class(name: &str) -> &'static str {
    let l = name.to_lowercase();
    if l.ends_with(".m4a") {
        "m4a — конвертировать"
    } else if l.ends_with(".ogg") {
        "ogg — конвертировать"
    } else if l.ends_with(".aac") {
        "aac — конвертировать"
    } else if l.rfind('.').is_none() {
        "без расширения (Проводник может скрывать расширения — уточнить путь на этапе §4.4)"
    } else {
        "не аудио — игнорировать"
    }
}

// Свойства элемента UIA (ControlType + Name). Элемент НЕ освобождает.
unsafe fn read_uia_props(el: *mut c_void) -> (i32, String) {
    let evt: &IUIAutomationElementVtbl = &**(el as *const *const IUIAutomationElementVtbl);
    let mut v_ct = VARIANT::empty();
    let hr_ct = (evt.get_current_property_value)(el, UIA_CONTROLTYPE_PROPERTY, &mut v_ct);
    let mut v_nm = VARIANT::empty();
    let hr_nm = (evt.get_current_property_value)(el, UIA_NAME_PROPERTY, &mut v_nm);

    let ct = if hr_ct == 0 && v_ct.vt == VT_I4 { v_ct.data.i4 } else { -1 };
    let name = if hr_nm == 0 && v_nm.vt == VT_BSTR && !v_nm.data.bstr.is_null() {
        let len = SysStringLen(v_nm.data.bstr) as usize;
        String::from_utf16_lossy(std::slice::from_raw_parts(v_nm.data.bstr, len))
    } else {
        String::new()
    };
    if hr_ct == 0 {
        VariantClear(&mut v_ct);
    }
    if hr_nm == 0 {
        VariantClear(&mut v_nm);
    }
    (ct, name)
}

unsafe fn describe_point(uia: *mut c_void, x: i32, y: i32) -> Option<(i32, String)> {
    let vt: &IUIAutomationVtbl = &**(uia as *const *const IUIAutomationVtbl);
    let mut el: *mut c_void = ptr::null_mut();
    let hr = (vt.element_from_point)(uia, POINT { x, y }, &mut el);
    if hr < 0 || el.is_null() {
        log_line(&format!("  ElementFromPoint({x},{y}): hr={hr:#x}"));
        return None;
    }
    let (ct, name) = read_uia_props(el);
    let evt: &IUIAutomationElementVtbl = &**(el as *const *const IUIAutomationElementVtbl);
    (evt.release)(el);
    if name.is_empty() {
        None
    } else {
        Some((ct, name))
    }
}

fn is_audio_name(name: &str) -> bool {
    let l = name.to_lowercase();
    l.ends_with(".m4a") || l.ends_with(".ogg") || l.ends_with(".aac")
}

// Детект аудиоэлемента под курсором с запасным поиском строки списка.
// В новом Проводнике (Windows 11 26H2) ячейка имени в списке может отдавать
// не ListItem, а вложенный элемент (например «Имя», тип Edit) — прямой детект
// на нём не находит расширение. Тогда поднимаемся вверх по дереву
// (ControlViewWalker.GetParentElement) и ищем ListItem с аудио-расширением —
// так CTRL+клик работает по всей строке файла, а не только по иконке.
unsafe fn detect_audio_element(uia: *mut c_void, x: i32, y: i32) -> Option<String> {
    let vt: &IUIAutomationVtbl = &**(uia as *const *const IUIAutomationVtbl);
    let mut el: *mut c_void = ptr::null_mut();
    let hr = (vt.element_from_point)(uia, POINT { x, y }, &mut el);
    if hr < 0 || el.is_null() {
        log_line(&format!("  ElementFromPoint({x},{y}): hr={hr:#x}"));
        return None;
    }
    let evt: &IUIAutomationElementVtbl = &**(el as *const *const IUIAutomationElementVtbl);

    // 1) Элемент прямо под курсором.
    let (ct0, name0) = read_uia_props(el);
    if is_audio_name(&name0) {
        log_line(&format!("  элемент: «{name0}» ({}, id={ct0})", control_type_name(ct0)));
        (evt.release)(el);
        return Some(name0);
    }
    log_line(&format!(
        "  элемент: «{name0}» ({}, id={ct0}) — ищу строку списка выше по дереву",
        control_type_name(ct0)
    ));

    // 2) Фолбэк: вверх по ControlView, максимум 6 уровней.
    // Владение: cur — владеемый элемент; на каждой итерации освобождаем cur
    // и переходим на parent (владение переходит к нему).
    let mut result: Option<String> = None;
    let mut walker: *mut c_void = ptr::null_mut();
    let hr_w = (vt.control_view_walker)(uia, &mut walker);
    if hr_w < 0 || walker.is_null() {
        (evt.release)(el);
        return None;
    }
    let wvt: &IUIAutomationTreeWalkerVtbl = &**(walker as *const *const IUIAutomationTreeWalkerVtbl);
    let mut cur = el;
    for _ in 0..6 {
        let mut parent: *mut c_void = ptr::null_mut();
        let hr_p = (wvt.get_parent_element)(walker, cur, &mut parent);
        if hr_p < 0 || parent.is_null() {
            break;
        }
        let (ct, name) = read_uia_props(parent);
        if is_audio_name(&name) {
            log_line(&format!("  строка списка: «{name}» ({}, id={ct})", control_type_name(ct)));
            result = Some(name);
        }
        let cevt: &IUIAutomationElementVtbl = &**(cur as *const *const IUIAutomationElementVtbl);
        (cevt.release)(cur);
        cur = parent;
        if result.is_some() {
            break;
        }
    }
    let cevt: &IUIAutomationElementVtbl = &**(cur as *const *const IUIAutomationElementVtbl);
    (cevt.release)(cur);
    (wvt.release)(walker);
    result
}

// Обработка зафиксированного жеста: CTRL+ЛКМ → проверка фокуса → UIA-детект.
unsafe fn handle_pending(uia: *mut c_void) {
    if !PENDING.swap(false, Ordering::Acquire) {
        return;
    }
    let x = PENDING_X.load(Ordering::Relaxed);
    let y = PENDING_Y.load(Ordering::Relaxed);
    log_line(&format!("ЖЕСТ: CTRL+ЛКМ в ({x}, {y})"));
    // Проводник активируется обработкой самого клика — даём ему ~400 мс,
    // опрашивая передний процесс (иначе гонка: проверяем до активации).
    let mut is_exp = foreground_process_is_explorer();
    for _ in 0..20 {
        if is_exp {
            break;
        }
        Sleep(20);
        is_exp = foreground_process_is_explorer();
    }
    if !is_exp {
        log_line("  передний процесс — не explorer.exe, пропуск");
        return;
    }
    match detect_audio_element(uia, x, y) {
        Some(name) => {
            // Этап 3 (§4.4): для аудиофайлов показываем окошко выбора формата.
            let fg = GetForegroundWindow();
            if !fg.is_null() {
                GESTURE_HWND.store(fg as isize, Ordering::Relaxed);
                show_popup(x, y, &name);
            }
        }
        None => log_line("  аудио-элемент под курсором не найден — попап не показываю"),
    }
}

// Low-level hook: только фиксируем координаты CTRL+кликов, событие НЕ подавляем
// (Проводник обрабатывает клик как обычно: CTRL+клик выделяет файл — удобно).
unsafe extern "system" fn low_level_hook(nCode: i32, wParam: WPARAM, lParam: LPARAM) -> LRESULT {
    if nCode >= 0 {
        let info = &*(lParam as *const MSLLHOOKSTRUCT);
        // Задача 2: клик мимо попапа (вне его окна) — закрываем меню.
        // Хук установлен в главном потоке, поэтому DestroyWindow здесь безопасен.
        if wParam == WM_LBUTTONDOWN as usize || wParam == WM_RBUTTONDOWN as usize {
            let popup = POPUP_HWND.load(Ordering::Acquire) as HWND;
            if !popup.is_null() {
                let mut r = RECT {
                    left: 0,
                    top: 0,
                    right: 0,
                    bottom: 0,
                };
                if GetWindowRect(popup, &mut r) != 0 {
                    let outside = info.pt.x < r.left
                        || info.pt.x >= r.right
                        || info.pt.y < r.top
                        || info.pt.y >= r.bottom;
                    if outside {
                        DestroyWindow(popup);
                    }
                }
            }
            // Клик мимо меню трея — закрыть его (тем же принципом).
            let tmenu = TRAYMENU_HWND.load(Ordering::Acquire) as HWND;
            if !tmenu.is_null() {
                let mut r = RECT {
                    left: 0,
                    top: 0,
                    right: 0,
                    bottom: 0,
                };
                if GetWindowRect(tmenu, &mut r) != 0 {
                    let outside = info.pt.x < r.left
                        || info.pt.x >= r.right
                        || info.pt.y < r.top
                        || info.pt.y >= r.bottom;
                    if outside {
                        DestroyWindow(tmenu);
                    }
                }
            }
        }
        if wParam == WM_LBUTTONDOWN as usize && ctrl_pressed() {
            PENDING_X.store(info.pt.x, Ordering::Relaxed);
            PENDING_Y.store(info.pt.y, Ordering::Relaxed);
            PENDING.store(true, Ordering::Release);
        }
    }
    CallNextHookEx(ptr::null_mut(), nCode, wParam, lParam)
}

unsafe fn register_hooks() -> (HHOOK, HHOOK) {
    let kb = SetWindowsHookExW(WH_KEYBOARD_LL, Some(low_level_hook), ptr::null_mut(), 0);
    let ms = SetWindowsHookExW(WH_MOUSE_LL, Some(low_level_hook), ptr::null_mut(), 0);
    (kb, ms)
}

// ============ Этап 3 (§4.4): всплывающее окошко + запуск ffmpeg ============

fn wstr(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

// --- UI «Затмение»: отрисовка попапа ---

fn lerp_u32(a: u32, b: u32, t: f32) -> u32 {
    let l = |x: u32, y: u32, t: f32| (x as f32 + (y as f32 - x as f32) * t).round() as u32;
    l(a & 0xFF, b & 0xFF, t) | (l((a >> 8) & 0xFF, (b >> 8) & 0xFF, t) << 8)
        | (l((a >> 16) & 0xFF, (b >> 16) & 0xFF, t) << 16)
}

fn hover_at(x: i32, y: i32) -> i32 {
    // Кнопка — один круг: левая половина FLAC (0), правая MP3 (1).
    let dx = x - BTN_CX;
    let dy = y - BTN_CY;
    if dx * dx + dy * dy <= (BTN_R + 2) * (BTN_R + 2) {
        return if x < BTN_CX { 0 } else { 1 };
    }
    -1
}

unsafe fn paint_popup(hdc: *mut c_void) {
    // 1) Фон цветовым ключом: всё вокруг круга прозрачное.
    let mut full = RECT {
        left: 0,
        top: 0,
        right: POPUP_W,
        bottom: POPUP_H,
    };
    let key = CreateSolidBrush(COLORREF_KEY);
    FillRect(hdc, &mut full, key);
    DeleteObject(key);

    let hov = POPUP_HOVER.load(Ordering::Relaxed);
    let press = POPUP_PRESS.load(Ordering::Relaxed);
    // Состояние половины: 2 — нажата, 1 — наведение, 0 — обычная.
    let state = |which: i32| -> u32 {
        if press == which {
            2
        } else if hov == which {
            1
        } else {
            0
        }
    };
    let cx = BTN_CX;
    let cy = BTN_CY;
    let r = BTN_R;

    // 2) Две половины одного круга (FLAC слева, MP3 справа): строки пикселей —
    //    для каждого ряда считается хорда круга и заливается своя половина.
    //    (Без CreateEllipticRgn/CombineRgn: в этой ОС CombineRgn возвращал NULL.)
    let r2 = (r * r) as f32;
    for which in [0i32, 1] {
        let (c1, c2) = match (which, state(which)) {
            (0, 0) => (0x003D_C2FFu32, 0x0000_8CFFu32), // (255,194,61) → (255,140,0)
            (0, 1) => (0x008A_E0FF, 0x0030_ABFF),       // светлее при наведении
            (0, 2) => (0x00D8_F6FF, 0x0074_D3FF),       // ещё светлее при нажатии
            (1, 0) => (0x002E_B0FF, 0x0000_73FF),       // (255,176,46) → (255,115,0)
            (1, 1) => (0x008A_D9FF, 0x0030_9AFF),
            (1, 2) => (0x00D0_F3FF, 0x006E_CFFF),
            _ => (0u32, 0u32),
        };
        let mut yy = 0i32;
        while yy < 2 * r {
            let dyf = yy as f32 + 0.5 - (r as f32); // смещение строки от центра круга
            let hw = (r2 - dyf * dyf).max(0.0).sqrt();
            if hw >= 0.75 {
                let t = yy as f32 / (2 * r - 1) as f32;
                let b = CreateSolidBrush(lerp_u32(c1, c2, t));
                let xl = (cx as f32 - hw).round() as i32;
                let xr = (cx as f32 + hw).round() as i32;
                let mut br = RECT {
                    left: if which == 0 { xl } else { cx },
                    top: cy - r + yy,
                    right: if which == 0 { cx } else { xr },
                    bottom: cy - r + yy + 1,
                };
                FillRect(hdc, &mut br, b);
                DeleteObject(b);
            }
            yy += 1;
        }
    }
    // Тонкий разделитель половин.
    let div = CreateSolidBrush(COLORREF_BORDER);
    let mut dr = RECT {
        left: cx - 1,
        top: cy - r + 4,
        right: cx + 1,
        bottom: cy + r - 4,
    };
    FillRect(hdc, &mut dr, div);
    DeleteObject(div);
    // 3) Подписи FLAC (левая половина) и MP3 (правая).
    let face = wstr("Segoe UI");
    SetBkMode(hdc, 1);
    let btn_font = CreateFontW(-14, 0, 0, 0, 600, 0, 0, 0, 204, 3, 2, 4, 0, face.as_ptr());
    if !btn_font.is_null() {
        let of = SelectObject(hdc, btn_font);
        SetTextColor(hdc, COLORREF_TEXT);
        let mut fl = RECT {
            left: cx - r,
            top: cy - 14,
            right: cx,
            bottom: cy + 14,
        };
        DrawTextW(
            hdc,
            wstr("FLAC").as_ptr(),
            -1,
            &mut fl,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE,
        );
        let mut mp = RECT {
            left: cx,
            top: cy - 14,
            right: cx + r,
            bottom: cy + 14,
        };
        DrawTextW(
            hdc,
            wstr("MP3").as_ptr(),
            -1,
            &mut mp,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE,
        );
        SelectObject(hdc, of);
    }
}

unsafe fn refresh_popup() {
    let h = POPUP_HWND.load(Ordering::Relaxed);
    if h != 0 {
        PostMessageW(h as HWND, WM_APP_REFRESH, 0, 0);
    }
}

fn set_popup_status(s: &str) {
    if let Ok(mut g) = POPUP_STATUS.lock() {
        *g = s.to_string();
    }
    unsafe {
        refresh_popup();
    }
}

// Превью UI «Затмение» без вызова из Проводника: --ui-demo [x y].
fn ui_demo(x: i32, y: i32) {
    unsafe {
        show_popup(x, y, "demo — 8 дек., 15.29.m4a");
        let mut msg = MSG {
            hwnd: ptr::null_mut(),
            message: 0,
            wParam: 0,
            lParam: 0,
            time: 0,
            pt: POINT { x: 0, y: 0 },
        };
        let start = GetTickCount64();
        loop {
            while PeekMessageW(&mut msg, ptr::null_mut(), 0, 0, PM_REMOVE) != 0 {
                if msg.message == WM_QUIT {
                    return;
                }
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            // Выход, когда попап закрыт (Esc/клик мимо) или по таймауту.
            if POPUP_HWND.load(Ordering::Relaxed) == 0 || GetTickCount64() - start > 120_000 {
                break;
            }
            Sleep(10);
        }
    }
}

// Запуск powershell-хелпера без окна; возвращает первую непустую строку stdout.
fn run_ps(script: &str) -> Option<String> {
    use std::os::windows::process::CommandExt;
    let out = std::process::Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Command", script])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .ok()?;
    let text = String::from_utf8_lossy(&out.stdout).to_string();
    text.lines()
        .map(str::trim)
        .find(|l| !l.is_empty())
        .map(str::to_string)
}

// Обёртка вокруг Shell COM (Shell.Application.Windows): ищет окно Проводника
// по HWND и выполняет тело скрипта для найденного окна.
fn ps_script(body: &str, hwnd_exp: isize) -> String {
    const HEAD: &str = "$ErrorActionPreference='Continue'\n[Console]::OutputEncoding=[Text.Encoding]::UTF8\ntry{\n$s=New-Object -ComObject Shell.Application\n$h=[int64]HWND_PH\nforeach($w in $s.Windows()){\nif([int64]$w.HWND -eq $h){\n";
    const TAIL: &str = "\nbreak\n}\n}\n}catch{}\n";
    let mut s = String::from(HEAD);
    s.push_str(body);
    s.push_str(TAIL);
    s.replace("HWND_PH", &hwnd_exp.to_string())
}

// Полный путь к файлу, на который пришёл клик:
// 1) выделенный элемент окна Проводника (клик-то проходит наружу и выделяет файл);
// 2) фолбэк: путь папки окна + имя из UIA (актуально, если расширения скрыты).
fn resolve_explorer_path(hwnd_exp: isize, name: &str) -> Option<String> {
    let sel_body =
        "try{ foreach($i in $w.Document.SelectedItems()){ try{$i.Path}catch{$i.FolderItem.Path}; break } }catch{}\n";
    let mut got = run_ps(&ps_script(sel_body, hwnd_exp));
    if got.is_none() {
        let folder = run_ps(&ps_script(
            "try{ $w.Document.Folder.Self.Path }catch{}\n",
            hwnd_exp,
        ));
        if let Some(folder) = folder {
            let cand = format!("{}\\{}", folder.trim_end_matches('\\'), name);
            if std::path::Path::new(&cand).exists() {
                got = Some(cand);
            }
        }
    }
    got.filter(|p| p.contains(":\\") && std::path::Path::new(p.trim()).exists())
        .map(|p| p.trim().to_string())
}

fn find_ffmpeg() -> String {
    let local = "D:\\GitHub\\ffmpeg\\bin\\ffmpeg.exe";
    if std::path::Path::new(local).exists() {
        return local.to_string();
    }
    "ffmpeg".to_string() // из PATH
}

// Конвертация (выполняется в фоновом потоке, главный цикл не блокирует):
fn convert_job(hwnd_exp: isize, name: &str, target_ext: &str) -> Result<String, String> {
    let src = resolve_explorer_path(hwnd_exp, name)
        .ok_or_else(|| "путь к файлу не определён".to_string())?;
    let src_l = src.to_lowercase();
    if !(src_l.ends_with(".m4a") || src_l.ends_with(".ogg") || src_l.ends_with(".aac")) {
        return Err(format!("не аудиофайл: {src}"));
    }
    let path = std::path::Path::new(&src);
    let dir = path.parent().ok_or_else(|| "у источника нет каталога".to_string())?;
    let stem = path
        .file_stem()
        .ok_or_else(|| "у источника нет имени".to_string())?
        .to_string_lossy()
        .to_string();
    let dst_s = dir.join(format!("{stem}.{target_ext}")).to_string_lossy().to_string();
    set_popup_status("Конвертация…");
    use std::os::windows::process::CommandExt;
    let mut cmd = std::process::Command::new(find_ffmpeg());
    cmd.creation_flags(CREATE_NO_WINDOW);
    cmd.args(["-hide_banner", "-loglevel", "error", "-y", "-i", &src, &dst_s]);
    let out = cmd
        .output()
        .map_err(|e| format!("ffmpeg не запускается: {e}"))?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr)
            .lines()
            .next()
            .unwrap_or("неизвестная ошибка")
            .to_string();
        return Err(format!("ffmpeg: {err}"));
    }
    Ok(dst_s)
}

fn start_conversion(target_ext: &str) {
    if CONVERTING.swap(true, Ordering::Acquire) {
        return; // конвертация уже идёт
    }
    let name = POPUP_TITLE
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone();
    let hwnd_exp = GESTURE_HWND.load(Ordering::Relaxed);
    set_popup_status("Определение пути…");
    let ext = target_ext.to_string();
    std::thread::spawn(move || {
        let result = convert_job(hwnd_exp, &name, &ext);
        match result {
            Ok(dst) => {
                log_line(&format!("конвертация завершена: {dst}"));
                set_popup_status(&format!("Готово: {dst}"));
            }
            Err(e) => {
                log_line(&format!("конвертация не удалась: {e}"));
                set_popup_status(&format!("Ошибка: {e}"));
            }
        }
        CONVERTING.store(false, Ordering::Release);
    });
}

unsafe extern "system" fn popup_wndproc(
    hWnd: HWND,
    msg: u32,
    wParam: usize,
    lParam: isize,
) -> LRESULT {
    match msg {
        WM_ERASEBKGND => 1,
        WM_CLOSE | WM_DESTROY => {
            if msg == WM_DESTROY {
                POPUP_HWND.store(0, Ordering::Release);
            }
            DefWindowProcW(hWnd, msg, wParam, lParam)
        }
        WM_KEYDOWN => {
            if wParam as i32 == VK_ESCAPE {
                DestroyWindow(hWnd);
            }
            0
        }
        WM_APP_REFRESH => {
            InvalidateRect(hWnd, ptr::null_mut(), 0);
            0
        }
        WM_MOUSEMOVE => {
            let x = (lParam & 0xFFFF) as u16 as i16 as i32;
            let y = ((lParam >> 16) & 0xFFFF) as u16 as i16 as i32;
            let h = hover_at(x, y);
            if h != POPUP_HOVER.swap(h, Ordering::Relaxed) {
                InvalidateRect(hWnd, ptr::null_mut(), 0);
            }
            0
        }
        WM_LBUTTONDOWN => {
            let x = (lParam & 0xFFFF) as u16 as i16 as i32;
            let y = ((lParam >> 16) & 0xFFFF) as u16 as i16 as i32;
            let h = hover_at(x, y);
            if h == 0 || h == 1 {
                //_half подсвечивается нажатой (светлее), затем старт конвертации.
                POPUP_PRESS.store(h, Ordering::Relaxed);
                InvalidateRect(hWnd, ptr::null_mut(), 0);
                start_conversion(if h == 0 { "flac" } else { "mp3" });
            }
            0
        }
        WM_LBUTTONUP => {
            if POPUP_PRESS.load(Ordering::Relaxed) != -1 {
                POPUP_PRESS.store(-1, Ordering::Relaxed);
                InvalidateRect(hWnd, ptr::null_mut(), 0);
            }
            0
        }
        WM_PAINT => {
            // Двойная буферизация: рисуем в оффскрин-DC и выставляем одним
            // BitBlt — иначе layered-окно показывает каждый шаг отрисовки.
            let hdc = GetDC(hWnd);
            if !hdc.is_null() {
                let mdc = CreateCompatibleDC(hdc);
                let bmp = CreateCompatibleBitmap(hdc, POPUP_W, POPUP_H);
                if !mdc.is_null() && !bmp.is_null() {
                    let ob = SelectObject(mdc, bmp);
                    paint_popup(mdc);
                    BitBlt(hdc, 0, 0, POPUP_W, POPUP_H, mdc, 0, 0, 0x00CC_0020); // SRCCOPY
                    SelectObject(mdc, ob);
                }
                if !bmp.is_null() {
                    DeleteObject(bmp);
                }
                if !mdc.is_null() {
                    DeleteDC(mdc);
                }
                ReleaseDC(hWnd, hdc);
            }
            ValidateRect(hWnd, ptr::null_mut());
            0
        }
        _ => DefWindowProcW(hWnd, msg, wParam, lParam),
    }
}

unsafe fn show_popup(x: i32, y: i32, name: &str) {
    let old = POPUP_HWND.load(Ordering::Relaxed);
    if old != 0 {
        DestroyWindow(old as HWND);
    }
    if !POPUP_CLASS_OK.load(Ordering::Relaxed) {
        let hinst = GetModuleHandleW(ptr::null());
        let class_name = wstr("AudioConvertPopup");
        let wc = WNDCLASSEXW {
            cb_size: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: 0,
            lpfn_wnd_proc: Some(popup_wndproc),
            cb_cls_extra: 0,
            cb_wnd_extra: 0,
            h_instance: hinst,
            h_icon: ptr::null_mut(),
            h_cursor: ptr::null_mut(),
            h_brush_background: ptr::null_mut(),
            lpsz_menu_name: ptr::null(),
            lpsz_class_name: class_name.as_ptr(),
            h_icon_sm: ptr::null_mut(),
        };
        if RegisterClassExW(&wc) == 0 {
            log_line(&format!(
                "попап: RegisterClassExW не удался, GetLastError={}",
                unsafe { GetLastError() }
            ));
            return;
        }
        POPUP_CLASS_OK.store(true, Ordering::Relaxed);
    }
    if let Ok(mut g) = POPUP_TITLE.lock() {
        *g = name.to_string();
    }
    set_popup_status("Выберите целевой формат");

    let mut wa = RECT {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    };
    SystemParametersInfoW(
        SPI_GETWORKAREA,
        std::mem::size_of::<RECT>() as u32,
        &mut wa as *mut RECT as *mut c_void,
        0,
    );
    let mut px = x + 8;
    let mut py = y + 24;
    if px + POPUP_W > wa.right {
        px = wa.right - POPUP_W - 8;
    }
    if px < wa.left {
        px = wa.left + 8;
    }
    if py + POPUP_H > wa.bottom {
        py = y - POPUP_H - 8;
        if py < wa.top {
            py = wa.top + 8;
        }
    }
    let hinst = GetModuleHandleW(ptr::null());
    let class_name = wstr("AudioConvertPopup");
    let title = wstr("Конвертация");
    let hwnd = CreateWindowExW(
        WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
        class_name.as_ptr(),
        title.as_ptr(),
        WS_POPUP | WS_VISIBLE,
        px,
        py,
        POPUP_W,
        POPUP_H,
        ptr::null_mut(),
        ptr::null_mut(),
        hinst,
        ptr::null_mut(),
    );
    if hwnd.is_null() {
        log_line("попап: CreateWindowExW не удался");
        return;
    }
    SetLayeredWindowAttributes(hwnd, COLORREF_KEY, 220, LWA_ALPHA | LWA_COLORKEY);
    POPUP_HWND.store(hwnd as isize, Ordering::Release);
    SetForegroundWindow(hwnd);
    log_line(&format!("попап показан в ({px},{py}) для «{name}»"));
}

// --- Режим --probe-grid: скан окна «_test — проводник» на ListItems (§4.3/§4.4) ---

static GRID_TARGET: AtomicIsize = AtomicIsize::new(0);

unsafe extern "system" fn grid_enum_cb(hWnd: HWND, _lParam: isize) -> BOOL {
    let mut class = [0u16; 64];
    GetClassNameW(hWnd, class.as_mut_ptr(), 63);
    let clen = class.iter().position(|&c| c == 0).unwrap_or(class.len());
    let cls = String::from_utf16_lossy(&class[..clen]);
    if cls != "CabinetWClass" {
        return 1;
    }
    let mut title = [0u16; 256];
    GetWindowTextW(hWnd, title.as_mut_ptr(), 255);
    let tlen = title.iter().position(|&c| c == 0).unwrap_or(title.len());
    let t = String::from_utf16_lossy(&title[..tlen]);
    if t.starts_with("_test") {
        if GRID_TARGET.load(Ordering::Relaxed) == 0 {
            GRID_TARGET.store(hWnd as isize, Ordering::Relaxed);
        }
        println!("GRID win {hWnd:p} «{t}»");
    }
    1
}

fn probe_grid() {
    unsafe {
        let hr = CoInitializeEx(ptr::null_mut(), COINIT_APARTMENTTHREADED);
        if hr < 0 {
            std::process::exit(1);
        }
        let uia = create_uia();
        if uia.is_null() {
            CoUninitialize();
            std::process::exit(1);
        }
        GRID_TARGET.store(0, Ordering::Relaxed);
        EnumWindows(Some(grid_enum_cb), 0);
        let exp = GRID_TARGET.load(Ordering::Relaxed) as HWND;
        if exp.is_null() {
            println!("GRID: окно «_test — проводник» не найдено");
            CoUninitialize();
            std::process::exit(2);
        }
        let mut r = RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        GetWindowRect(exp, &mut r);
        println!(
            "GRID window ({},{})-({},{})",
            r.left, r.top, r.right, r.bottom
        );
        for iy in 0..14 {
            let y = r.top + (r.bottom - r.top) * (15 + iy * 6) / 100;
            for ix in 0..6 {
                let x = r.left + (r.right - r.left) * (8 + ix * 17) / 100;
                if let Some((ct, name)) = describe_point(uia, x, y) {
                    if !name.is_empty() {
                        println!("GRID {x} {y}: [{ct}] {name}");
                    }
                }
            }
        }
        println!("GRID_DONE");
        CoUninitialize();
    }
}

fn probe_scan(x0: i32, y0: i32, x1: i32, y1: i32, step: i32) {
    let step = step.max(4);
    unsafe {
        let hr = CoInitializeEx(ptr::null_mut(), COINIT_APARTMENTTHREADED);
        if hr < 0 {
            std::process::exit(1);
        }
        let uia = create_uia();
        if uia.is_null() {
            CoUninitialize();
            std::process::exit(1);
        }
        let mut y = y0;
        while y <= y1 {
            let mut x = x0;
            while x <= x1 {
                let hit = describe_point(uia, x, y)
                    .map(|(ct, name)| format!("[{ct}] {name}"))
                    .unwrap_or_else(|| "—".to_string());
                println!("SCAN {x} {y}: {hit}");
                x += step;
            }
            y += step;
        }
        println!("SCAN_DONE");
        CoUninitialize();
    }
}

// --- Режим --smoke: самотест хуков (этап 1), как раньше ---
fn smoke_test() {
    unsafe {
        let (kb, ms) = register_hooks();
        if kb.is_null() || ms.is_null() {
            eprintln!(
                "SKELETON_FAIL: SetWindowsHookExW null (kb={}, ms={})",
                kb as isize,
                ms as isize
            );
            std::process::exit(1);
        }
        println!("hooks registered: keyboard_ll={}, mouse_ll={}", kb as isize, ms as isize);

        let start = GetTickCount64();
        let mut msg = MSG {
            hwnd: ptr::null_mut(),
            message: 0,
            wParam: 0,
            lParam: 0,
            time: 0,
            pt: POINT { x: 0, y: 0 },
        };
        loop {
            if PeekMessageW(&mut msg, ptr::null_mut(), 0, 0, PM_REMOVE) != 0 {
                if msg.message == WM_QUIT {
                    break;
                }
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            } else if GetTickCount64() - start >= 500 {
                break;
            } else {
                Sleep(10);
            }
        }

        let ok_kb = UnhookWindowsHookEx(kb);
        let ok_ms = UnhookWindowsHookEx(ms);
        println!("unhooked: keyboard_ll={ok_kb}, mouse_ll={ok_ms}");
        if ok_kb != 0 && ok_ms != 0 {
            println!("SKELETON_OK");
        } else {
            std::process::exit(1);
        }
    }
}

unsafe fn create_uia() -> *mut c_void {
    let mut uia: *mut c_void = ptr::null_mut();
    let hr = CoCreateInstance(
        &CLSID_CUIAUTOMATION,
        ptr::null_mut(),
        CLSCTX_INPROC_SERVER,
        &IID_IUIAUTOMATION,
        &mut uia,
    );
    if hr < 0 || uia.is_null() {
        log_line(&format!("CoCreateInstance(CLSID_CUIAutomation): hr={hr:#x}"));
        return ptr::null_mut();
    }
    uia
}

// --- Режим --ua-probe: проверка UIA-обвязки на окне Проводника ---
fn ua_probe() {
    unsafe {
        let hr = CoInitializeEx(ptr::null_mut(), COINIT_APARTMENTTHREADED);
        if hr < 0 {
            log_line(&format!("CoInitializeEx: hr={hr:#x}"));
            std::process::exit(1);
        }
        let uia = create_uia();
        if uia.is_null() {
            CoUninitialize();
            std::process::exit(1);
        }
        log_line("UIA: CoCreateInstance(CUIAutomation) — OK");
        let vt = *(uia as *const *const IUIAutomationVtbl);
        let release_uia = |p: *mut c_void| ((*vt).release)(p);

        let class: Vec<u16> = "CabinetWClass".encode_utf16().chain(Some(0)).collect();
        let exp = FindWindowW(class.as_ptr(), ptr::null());
        if exp.is_null() {
            log_line("окно Проводника (CabinetWClass) не найдено — открой Проводник и повтори");
            release_uia(uia);
            CoUninitialize();
            std::process::exit(2);
        }
        let mut r = RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        GetWindowRect(exp, &mut r);
        log_line(&format!(
            "окно Проводника: ({},{})-({},{})",
            r.left, r.top, r.right, r.bottom
        ));
        let w = r.right - r.left;
        let h = r.bottom - r.top;
        for fy in [35i32, 50, 65] {
            let x = r.left + w / 2;
            let y = r.top + h * fy / 100;
            match describe_point(uia, x, y) {
                Some((ct, name)) => log_line(&format!(
                    "  точка ({x},{y}): «{name}» ({} id={ct}) → {}",
                    control_type_name(ct),
                    audio_class(&name)
                )),
                None => log_line(&format!("  точка ({x},{y}): элемент не определён")),
            }
        }
        let mut cp = POINT { x: 0, y: 0 };
        GetCursorPos(&mut cp);
        log_line(&format!(
            "курсор сейчас в ({},{}), ctrl_pressed={}",
            cp.x,
            cp.y,
            ctrl_pressed()
        ));

        release_uia(uia);
        CoUninitialize();
        println!("UA_PROBE_OK");
    }
}

// --- Фоновый режим (основной): хуки + message pump + обработка жестов ---
// ============ Иконка в трее (этап 4) ============

unsafe extern "system" fn tray_wndproc(
    hWnd: HWND,
    msg: u32,
    wParam: WPARAM,
    lParam: LPARAM,
) -> LRESULT {
    // Клик-события трея: обрабатываем и здесь (на случай прямой доставки в окно),
    // и в главном цикле (там их вылавливает PeekMessageW).
    if msg == TRAY_CALLBACK {
        handle_tray_event(lParam as u32);
        return 0;
    }
    DefWindowProcW(hWnd, msg, wParam, lParam)
}

// Единый обработчик события трея: ПКМ/ЛКМ — меню «Выход». Логируем каждый
// event: по логу видно, доходят ли клики shell до приложения вообще.
unsafe fn handle_tray_event(lparam: u32) {
    let ev = lparam & 0xFFFF;
    log_line(&format!("трей: событие {ev:#x}"));
    if ev == WM_RBUTTONUP || ev == WM_LBUTTONUP || ev == WM_LBUTTONDBLCLK {
        show_tray_menu();
    }
}

// Иконка 32x32, 1bpp: белый круг + чёрный треугольник «play», фон прозрачный.
unsafe fn make_tray_icon() -> *mut c_void {
    const S: i32 = 32;
    let mut xor = [0u8; 128];
    let mut and = [0u8; 128];
    for row in 0..S {
        let y = row as f32;
        let mut dw_xor: u32 = 0;
        let mut dw_and: u32 = 0;
        for col in 0..S {
            let x = col as f32;
            let dx = x - 15.5;
            let dy = y - 15.5;
            let in_circle = dx * dx + dy * dy <= 14.0 * 14.0;
            // Треугольник «play»: от x=13 (полувысота 8) до вершины x=22
            let in_tri =
                x >= 13.0 && x <= 22.0 && (y - 15.5).abs() <= 8.0 * (22.0 - x) / 9.0;
            if in_circle {
                // AND=0 — непрозрачно; XOR=1 — белый (треугольник остаётся чёрным)
                if !in_tri {
                    dw_xor |= 1u32 << (31 - col);
                }
            } else {
                // Прозрачный фон: AND=1
                dw_and |= 1u32 << (31 - col);
            }
        }
        let r = (S - 1 - row) as usize; // строки снизу вверх
        xor[r * 4..r * 4 + 4].copy_from_slice(&dw_xor.to_ne_bytes());
        and[r * 4..r * 4 + 4].copy_from_slice(&dw_and.to_ne_bytes());
    }
    let hinst = GetModuleHandleW(ptr::null());
    CreateIcon(hinst, S, S, 1, 1, and.as_ptr(), xor.as_ptr())
}

// --- Меню трея как собственное окно ------------------------------------
// Обычный TrackPopupMenu на Win11 26H2 не работает: flyout «скрытых значков»
// перехватывает фокус и меню мгновенно закрывается (проверено в логе: клик
// доходит, cmd=0). Поэтому свой layered-окно с пунктом «Выход»: клик по нему —
// выход, клик мимо — закрытие (через low_level_hook).
const TRAYMENU_W: i32 = 120;
const TRAYMENU_H: i32 = 36;
static TRAYMENU_HWND: AtomicIsize = AtomicIsize::new(0);
static TRAYMENU_CLASS_OK: AtomicBool = AtomicBool::new(false);
static TRAYMENU_HOVER: AtomicI32 = AtomicI32::new(0);

unsafe fn paint_traymenu(hdc: *mut c_void) {
    // Фон цветовым ключом — скруглённые углы прозрачные.
    let mut full = RECT {
        left: 0,
        top: 0,
        right: TRAYMENU_W,
        bottom: TRAYMENU_H,
    };
    let key = CreateSolidBrush(COLORREF_KEY);
    FillRect(hdc, &mut full, key);
    DeleteObject(key);
    // Стиль стандартного меню Windows (светлая тема): белая подложка,
    // тонкая серая рамка, при наведении — светло-голубая подсветка.
    let hover = TRAYMENU_HOVER.load(Ordering::Relaxed) == 1;
    let bg: u32 = if hover { 0x00FB_F1E5 } else { 0x00FF_FFFF }; // (229,241,251) или белый
    let null_pen = GetStockObject(8); // NULL_PEN
    let op = SelectObject(hdc, null_pen);
    let panel = CreateSolidBrush(bg);
    let ob = SelectObject(hdc, panel);
    RoundRect(hdc, 0, 0, TRAYMENU_W - 1, TRAYMENU_H - 1, 8, 8);
    SelectObject(hdc, op);
    SelectObject(hdc, ob);
    DeleteObject(panel);
    let border_color: u32 = 0x00D6_D6D6; // RGB(214,214,214)
    let border_pen = CreatePen(0, 1, border_color);
    let hollow = GetStockObject(5); // HOLLOW_BRUSH
    let bp = SelectObject(hdc, border_pen);
    let bh = SelectObject(hdc, hollow);
    RoundRect(hdc, 0, 0, TRAYMENU_W - 1, TRAYMENU_H - 1, 8, 8);
    SelectObject(hdc, bp);
    SelectObject(hdc, bh);
    DeleteObject(border_pen);
    // Текст: чёрный, Segoe UI, отступ слева как у пункта меню.
    let face = wstr("Segoe UI");
    SetBkMode(hdc, 1);
    let font = CreateFontW(-14, 0, 0, 0, 400, 0, 0, 0, 204, 3, 2, 4, 0, face.as_ptr());
    if !font.is_null() {
        let of = SelectObject(hdc, font);
        SetTextColor(hdc, 0x0000_0000);
        let mut r = RECT {
            left: 12,
            top: 0,
            right: TRAYMENU_W - 6,
            bottom: TRAYMENU_H,
        };
        DrawTextW(
            hdc,
            wstr("Выход").as_ptr(),
            -1,
            &mut r,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE,
        );
        SelectObject(hdc, of);
    }
}

unsafe extern "system" fn traymenu_wndproc(
    hWnd: HWND,
    msg: u32,
    wParam: WPARAM,
    lParam: isize,
) -> LRESULT {
    match msg {
        WM_ERASEBKGND => 1,
        WM_CLOSE | WM_DESTROY => {
            if msg == WM_DESTROY {
                TRAYMENU_HWND.store(0, Ordering::Release);
            }
            DefWindowProcW(hWnd, msg, wParam, lParam)
        }
        WM_MOUSEMOVE => {
            // Подсветка пункта при наведении — как у стандартного меню.
            let was = TRAYMENU_HOVER.swap(1, Ordering::Relaxed);
            if was == 0 {
                InvalidateRect(hWnd, ptr::null_mut(), 0);
            }
            0
        }
        WM_KEYDOWN => {
            if wParam as i32 == VK_ESCAPE {
                DestroyWindow(hWnd);
            }
            0
        }
        WM_LBUTTONDOWN => {
            log_line("трей-меню: клик по «Выход» — завершение сервиса");
            PostQuitMessage(0);
            0
        }
        WM_PAINT => {
            // Двойная буферизация (как в попапе) — без моргания.
            let hdc = GetDC(hWnd);
            if !hdc.is_null() {
                let mdc = CreateCompatibleDC(hdc);
                let bmp = CreateCompatibleBitmap(hdc, TRAYMENU_W, TRAYMENU_H);
                if !mdc.is_null() && !bmp.is_null() {
                    let ob = SelectObject(mdc, bmp);
                    paint_traymenu(mdc);
                    BitBlt(hdc, 0, 0, TRAYMENU_W, TRAYMENU_H, mdc, 0, 0, 0x00CC_0020);
                    SelectObject(mdc, ob);
                }
                if !bmp.is_null() {
                    DeleteObject(bmp);
                }
                if !mdc.is_null() {
                    DeleteDC(mdc);
                }
                ReleaseDC(hWnd, hdc);
            }
            ValidateRect(hWnd, ptr::null_mut());
            0
        }
        _ => DefWindowProcW(hWnd, msg, wParam, lParam),
    }
}

unsafe fn show_tray_menu() {
    // Повторный клик по иконке — закрыть меню.
    let old = TRAYMENU_HWND.load(Ordering::Relaxed);
    if old != 0 {
        DestroyWindow(old as HWND);
        return;
    }
    if !TRAYMENU_CLASS_OK.load(Ordering::Relaxed) {
        let hinst = GetModuleHandleW(ptr::null());
        let class_name = wstr("AudioConvertTrayMenu");
        let wc = WNDCLASSEXW {
            cb_size: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: 0,
            lpfn_wnd_proc: Some(traymenu_wndproc),
            cb_cls_extra: 0,
            cb_wnd_extra: 0,
            h_instance: hinst,
            h_icon: ptr::null_mut(),
            h_cursor: ptr::null_mut(),
            h_brush_background: ptr::null_mut(),
            lpsz_menu_name: ptr::null(),
            lpsz_class_name: class_name.as_ptr(),
            h_icon_sm: ptr::null_mut(),
        };
        if RegisterClassExW(&wc) == 0 {
            log_line(&format!(
                "трей-меню: RegisterClassExW не удался, GetLastError={}",
                GetLastError()
            ));
            return;
        }
        TRAYMENU_CLASS_OK.store(true, Ordering::Relaxed);
    }
    // Позиция: под курсором, с уводом в рабочую область.
    let mut pt = POINT { x: 0, y: 0 };
    GetCursorPos(&mut pt);
    let mut wa = RECT {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    };
    SystemParametersInfoW(
        SPI_GETWORKAREA,
        std::mem::size_of::<RECT>() as u32,
        &mut wa as *mut RECT as *mut c_void,
        0,
    );
    let mut px = pt.x - TRAYMENU_W / 2;
    let mut py = pt.y + 4;
    if px + TRAYMENU_W > wa.right {
        px = wa.right - TRAYMENU_W - 8;
    }
    if px < wa.left {
        px = wa.left + 8;
    }
    if py + TRAYMENU_H > wa.bottom {
        py = pt.y - TRAYMENU_H - 8;
    }
    let hinst = GetModuleHandleW(ptr::null());
    let title = wstr("audio-convert");
    let hwnd = CreateWindowExW(
        WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
        wstr("AudioConvertTrayMenu").as_ptr(),
        title.as_ptr(),
        WS_POPUP | WS_VISIBLE,
        px,
        py,
        TRAYMENU_W,
        TRAYMENU_H,
        ptr::null_mut(),
        ptr::null_mut(),
        hinst,
        ptr::null_mut(),
    );
    if hwnd.is_null() {
        log_line("трей-меню: CreateWindowExW не удалось");
        return;
    }
    // Непрозрачное меню (только скруглённые углы — прозрачные).
    SetLayeredWindowAttributes(hwnd, COLORREF_KEY, 255, LWA_ALPHA | LWA_COLORKEY);
    TRAYMENU_HWND.store(hwnd as isize, Ordering::Release);
    SetForegroundWindow(hwnd);
    log_line(&format!("трей-меню: показано в ({px},{py})"));
}

// Создаёт message-only окно и ставит иконку в трей.
// Возвращает (tray_hwnd, hicon) либо (null, null) при неудаче.
unsafe fn setup_tray() -> (HWND, *mut c_void) {
    let null_pair = (ptr::null_mut(), ptr::null_mut());
    let hinst = GetModuleHandleW(ptr::null());
    let class_name = wstr("AudioConvertTray");
    let wc = WNDCLASSEXW {
        cb_size: std::mem::size_of::<WNDCLASSEXW>() as u32,
        style: 0,
        lpfn_wnd_proc: Some(tray_wndproc),
        cb_cls_extra: 0,
        cb_wnd_extra: 0,
        h_instance: hinst,
        h_icon: ptr::null_mut(),
        h_cursor: ptr::null_mut(),
        h_brush_background: ptr::null_mut(),
        lpsz_menu_name: ptr::null(),
        lpsz_class_name: class_name.as_ptr(),
        h_icon_sm: ptr::null_mut(),
    };
    if RegisterClassExW(&wc) == 0 {
        log_line(&format!(
            "трей: RegisterClassExW не удался, GetLastError={}",
            GetLastError()
        ));
        return null_pair;
    }
    let title = wstr("AudioConvertTray");
    // Обычное скрытое окно (не message-only: shell Win11 не показывает
    // иконки, привязанные к HWND_MESSAGE). Скрыто: нет WS_VISIBLE,
    // вне экрана, WS_EX_TOOLWINDOW — не aparece ни в тасбаре, ни в Alt+Tab.
    let tray = CreateWindowExW(
        WS_EX_TOOLWINDOW,
        class_name.as_ptr(),
        title.as_ptr(),
        0,
        -32000,
        -32000,
        1,
        1,
        ptr::null_mut(),
        ptr::null_mut(),
        hinst,
        ptr::null_mut(),
    );
    if tray.is_null() {
        log_line(&format!(
            "трей: CreateWindowExW не удалось, GetLastError={}",
            GetLastError()
        ));
        return null_pair;
    }
    let icon = make_tray_icon();
    if icon.is_null() {
        log_line(&format!(
            "трей: CreateIcon не удался, GetLastError={}",
            GetLastError()
        ));
    } else {
        let mut ii: ICONINFO = std::mem::zeroed();
        let ok_ii = GetIconInfo(icon, &mut ii);
        log_line(&format!(
            "трей: иконка создана hwnd-less check: GetIconInfo={ok_ii} mask={} color={}",
            ii.hbm_mask as isize,
            ii.hbm_color as isize
        ));
    }
    let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
    nid.cb_size = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
    nid.h_wnd = tray;
    nid.u_id = 1;
    nid.u_flags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
    nid.u_callback_message = TRAY_CALLBACK;
    nid.h_icon = icon;
    let tip = wstr("audio-convert: CTRL+ЛКМ по .m4a/.ogg/.aac в Проводнике");
    for (i, ch) in tip.iter().take(127).enumerate() {
        nid.sz_tip[i] = *ch;
    }
    if Shell_NotifyIconW(NIM_ADD, &nid) == 0 {
        log_line("трей: Shell_NotifyIconW(NIM_ADD) не удался");
        return null_pair;
    }
    // Win11-трюк: повторный NIM_MODIFY через ~1с иногда нужен, чтобы
    // shell отрисовал только что добавленную иконку.
    Sleep(1000);
    nid.u_flags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
    if Shell_NotifyIconW(1 /* NIM_MODIFY */, &nid) == 0 {
        log_line("трей: Shell_NotifyIconW(NIM_MODIFY) не удался");
    }
    log_line(&format!(
        "трей: иконка установлена (ПКМ — меню «Выход»), hwnd={}",
        tray as isize
    ));
    (tray, icon)
}

unsafe fn remove_tray(tray_hwnd: HWND, tray_icon: *mut c_void) {
    if !tray_hwnd.is_null() {
        let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
        nid.cb_size = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
        nid.h_wnd = tray_hwnd;
        nid.u_id = 1;
        Shell_NotifyIconW(NIM_DELETE, &nid);
        DestroyWindow(tray_hwnd);
    }
    if !tray_icon.is_null() {
        DestroyIcon(tray_icon);
    }
}

// Автозапуск: идемпотентная регистрация себя в HKCU\...\Run (старт с входом
// пользователя). Убрать: reg delete "HKCU\Software\Microsoft\Windows\CurrentVersion\Run" /v AudioConvert /f
unsafe fn ensure_autostart() {
    const HKEY_CURRENT_USER: HKEY = 0x8000_0001usize as HKEY;
    const KEY_SET_VALUE: u32 = 0x0002;
    const REG_SZ: u32 = 1;
    let exe = match std::env::current_exe() {
        Ok(p) => p,
        Err(_) => {
            log_line("автозапуск: не удалось определить путь к exe");
            return;
        }
    };
    let value = wstr(&format!("\"{}\"", exe.display()));
    let sub = wstr("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
    let name = wstr("AudioConvert");
    let mut hkey: HKEY = ptr::null_mut();
    let rc = RegCreateKeyExW(
        HKEY_CURRENT_USER,
        sub.as_ptr(),
        0,
        ptr::null_mut(),
        0,
        KEY_SET_VALUE,
        ptr::null(),
        &mut hkey,
        ptr::null_mut(),
    );
    if rc != 0 {
        log_line(&format!("автозапуск: RegCreateKeyExW rc={rc:#x}"));
        return;
    }
    let rc2 = RegSetValueExW(
        hkey,
        name.as_ptr(),
        0,
        REG_SZ,
        value.as_ptr() as *const u8,
        (value.len() * 2) as u32,
    );
    RegCloseKey(hkey);
    if rc2 == 0 {
        log_line("автозапуск: зарегистрирован в HKCU\\Run (AudioConvert)");
    } else {
        log_line(&format!("автозапуск: RegSetValueExW rc={rc2:#x}"));
    }
}

fn service() {
    unsafe {
        // Одна копия сервиса: если уже запущена (ручной запуск + автозапуск),
        // молча выходим, чтобы не дублировать попапы.
        let mutex_name = wstr("AudioConvertSingleInstance");
        let _mutex = CreateMutexW(ptr::null(), 0, mutex_name.as_ptr());
        if GetLastError() == 183 {
            // ERROR_ALREADY_EXISTS
            log_line("сервис: инстанс уже запущен, выходим");
            return;
        }
        let hr = CoInitializeEx(ptr::null_mut(), COINIT_APARTMENTTHREADED);
        if hr < 0 {
            log_line(&format!("CoInitializeEx: hr={hr:#x}"));
            std::process::exit(1);
        }
        let uia = create_uia();
        if uia.is_null() {
            CoUninitialize();
            std::process::exit(1);
        }
        let vt = *(uia as *const *const IUIAutomationVtbl);
        let release_uia = |p: *mut c_void| ((*vt).release)(p);
        log_line(&format!("сервис запущен, pid={}", std::process::id()));
        ensure_autostart();

        let (kb, ms) = register_hooks();
        if kb.is_null() || ms.is_null() {
            log_line(&format!(
                "ошибка регистрации hooks: kb={}, ms={}",
                kb as isize,
                ms as isize
            ));
            release_uia(uia);
            CoUninitialize();
            std::process::exit(1);
        }
        log_line("hooks зарегистрированы: CTRL+ЛКМ в Проводнике детектируется (клик не подавляется)");
        // Глобальный хоткей выхода: Ctrl+Alt+Q завершает сервис (см. WM_HOTKEY ниже).
        let hk_ok = RegisterHotKey(ptr::null_mut(), HOTKEY_EXIT_ID, MOD_ALT | MOD_CONTROL, VK_Q);
        if hk_ok == 0 {
            log_line("выход: хоткей Ctrl+Alt+Q зарегистрировать не удалось (вероятно, занят другой программой)");
        } else {
            log_line("выход: зарегистрирован глобальный хоткей Ctrl+Alt+Q");
        }
        // AUMID: без него Win10+ не показывает иконку процесса в трее.
        let aumid = wstr("audio-convert");
        let hr_aumid = SetCurrentProcessExplicitAppUserModelID(aumid.as_ptr());
        if hr_aumid != 0 {
            log_line(&format!("трей: SetCurrentProcessExplicitAppUserModelID hr={hr_aumid:#x}"));
        }
        let (tray_hwnd, tray_icon) = setup_tray();

        let mut msg = MSG {
            hwnd: ptr::null_mut(),
            message: 0,
            wParam: 0,
            lParam: 0,
            time: 0,
            pt: POINT { x: 0, y: 0 },
        };
        'run: loop {
            handle_pending(uia);
            loop {
                if PeekMessageW(&mut msg, ptr::null_mut(), 0, 0, PM_REMOVE) != 0 {
                    if msg.message == WM_QUIT {
                        break 'run;
                    }
                    if msg.message == WM_HOTKEY && msg.wParam as i32 == HOTKEY_EXIT_ID {
                        log_line("сервис: получен Ctrl+Alt+Q — выходим");
                        break 'run;
                    }
                    if !tray_hwnd.is_null() && msg.hwnd == tray_hwnd && msg.message == TRAY_CALLBACK
                    {
                        handle_tray_event(msg.lParam as u32);
                        continue;
                    }
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                } else {
                    break;
                }
            }
            Sleep(10);
        }

        remove_tray(tray_hwnd, tray_icon);
        UnregisterHotKey(ptr::null_mut(), HOTKEY_EXIT_ID);
        UnhookWindowsHookEx(kb);
        UnhookWindowsHookEx(ms);
        release_uia(uia);
        CoUninitialize();
        log_line("сервис остановлен");
    }
}

// GUI-подсистема: отладочные режимы переподключаются к консоли родителя,
// чтобы println! снова печатался в терминале (в режиме сервиса окно не нужно).
// Если стандартный вывод уже валиден (запуск из терминала/скрипта с пайпом),
// ничего не трогаем — иначе перенаправление у вело бы в консольный буфер
// вместо перехвата вывода вызывающей стороной.
unsafe fn attach_parent_console() {
    let out = GetStdHandle(-11i32 as u32);
    if out != ptr::null_mut() && out as isize != -1 {
        return;
    }
    if AttachConsole(0xFFFF_FFFF) == 0 {
        return; // запущен без консоли — просто молчим
    }
    let name = wstr("CONOUT$");
    let h = CreateFileW(
        name.as_ptr(),
        0xC000_0000, // GENERIC_READ | GENERIC_WRITE
        3,           // READ | WRITE
        ptr::null(),
        3, // OPEN_EXISTING
        0,
        ptr::null_mut(),
    );
    if h as isize != -1 {
        SetStdHandle(-11i32 as u32, h); // STD_OUTPUT_HANDLE
        SetStdHandle(-12i32 as u32, h); // STD_ERROR_HANDLE
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--smoke") {
        unsafe { attach_parent_console() };
        smoke_test();
        return;
    }
    if args.iter().any(|a| a == "--ua-probe") {
        unsafe { attach_parent_console() };
        ua_probe();
        return;
    }
    if args.iter().any(|a| a == "--probe-grid") {
        unsafe { attach_parent_console() };
        probe_grid();
        return;
    }
    if let Some(pos) = args.iter().position(|a| a == "--scan") {
        let nums: Vec<i32> = args[pos + 1..]
            .iter()
            .take(5)
            .filter_map(|s| s.parse().ok())
            .collect();
        if nums.len() == 5 {
            unsafe { attach_parent_console() };
            probe_scan(nums[0], nums[1], nums[2], nums[3], nums[4]);
            return;
        }
    }
    if args.iter().any(|a| a == "--ui-demo") {
        unsafe { attach_parent_console() };
        let mut dx = 760;
        let mut dy = 300;
        if let Some(v) = args.iter().skip(1).find_map(|s| s.parse().ok()) {
            dx = v;
        }
        if let Some(v) = args.iter().skip(2).find_map(|s| s.parse().ok()) {
            dy = v;
        }
        ui_demo(dx, dy);
        return;
    }
    service();
}
