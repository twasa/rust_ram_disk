use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use windows::core::{w, PCWSTR, PWSTR};
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    CreateFontW, GetSysColorBrush, CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, DEFAULT_CHARSET,
    DEFAULT_PITCH, FF_DONTCARE, FW_BOLD, FW_NORMAL, HFONT, OUT_DEFAULT_PRECIS, SYS_COLOR_INDEX,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Registry::{
    RegCloseKey, RegCreateKeyExW, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW,
    HKEY, HKEY_CURRENT_USER, KEY_READ, KEY_WRITE, REG_DWORD, REG_OPTION_NON_VOLATILE, REG_SZ,
};
use windows::Win32::UI::Controls::Dialogs::{
    GetSaveFileNameW, OFN_EXPLORER, OFN_PATHMUSTEXIST, OPENFILENAMEW,
};
use windows::Win32::UI::WindowsAndMessaging::*;

use crate::i18n::Language;
use crate::service::{self, ServiceConfig, ServiceState};
use crate::vfs;

pub const WM_APP_APPLY_SETTINGS: u32 = WM_APP + 201;
pub const WM_APP_SERVICE_STATE_CHANGED: u32 = WM_APP + 202;

// 控制項識別碼
const ID_DRIVE_COMBO: u16 = 101;
const ID_SIZE_COMBO: u16 = 102;
const ID_COMPRESS_COMBO: u16 = 103;
const ID_IMAGE_EDIT: u16 = 104;
const ID_BROWSE_BTN: u16 = 105;
const ID_AUTOSTART_CHECK: u16 = 106;
const ID_APPLY_BTN: u16 = 107;
const ID_CANCEL_BTN: u16 = 108;
const ID_STATUS_LABEL: u16 = 109;
const ID_LANG_COMBO: u16 = 110;
const ID_AUTODIRS_EDIT: u16 = 111;

const ID_SVC_INSTALL_START_BTN: u16 = 120;
const ID_SVC_START_BTN: u16 = 121;
const ID_SVC_STOP_BTN: u16 = 122;
const ID_SVC_UNINSTALL_BTN: u16 = 123;
const ID_SVC_STATUS_LABEL: u16 = 124;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SettingsConfig {
    pub mount_point: String,
    pub size: String,
    pub compress: String,
    pub image_path: Option<String>,
    pub auto_start: bool,
    pub language: Option<String>,
    pub auto_create_dirs: Vec<String>,
}

impl From<ServiceConfig> for SettingsConfig {
    fn from(s: ServiceConfig) -> Self {
        Self {
            mount_point: s.mount_point,
            size: s.size,
            compress: s.compress,
            image_path: s.image_path,
            auto_start: s.auto_start,
            language: s.language,
            auto_create_dirs: s.auto_create_dirs,
        }
    }
}

impl From<SettingsConfig> for ServiceConfig {
    fn from(s: SettingsConfig) -> Self {
        Self {
            mount_point: s.mount_point,
            size: s.size,
            compress: s.compress,
            image_path: s.image_path,
            auto_start: s.auto_start,
            language: s.language,
            auto_create_dirs: s.auto_create_dirs,
        }
    }
}

#[derive(Clone, Copy)]
struct SendHwnd(HWND);
unsafe impl Send for SendHwnd {}
unsafe impl Sync for SendHwnd {}

static PENDING_CONFIG: Mutex<Option<SettingsConfig>> = Mutex::new(None);
static CURRENT_SETTINGS_WINDOW: Mutex<Option<SendHwnd>> = Mutex::new(None);
static HOST_WINDOW: Mutex<Option<SendHwnd>> = Mutex::new(None);
static CLASS_REGISTERED: AtomicBool = AtomicBool::new(false);

/// 取出待套用之新設定 (由主訊息迴圈調用)
pub fn take_pending_config() -> Option<SettingsConfig> {
    PENDING_CONFIG.lock().unwrap().take()
}

/// 自登錄檔與全域設定檔讀取配置
pub fn load_config_from_registry(
    default_mount: &str,
    default_size: &str,
    default_compress: &str,
    default_image: Option<&str>,
) -> SettingsConfig {
    // 優先從 ServiceConfig (ProgramData/RustRamDisk/config.json) 讀取
    let svc_cfg = ServiceConfig::load();
    if ServiceConfig::config_path().exists() {
        return svc_cfg.into();
    }

    let mut config = SettingsConfig {
        mount_point: default_mount.to_string(),
        size: default_size.to_string(),
        compress: default_compress.to_string(),
        image_path: default_image.map(|s| s.to_string()),
        auto_start: false,
        language: None,
        auto_create_dirs: Vec::new(),
    };

    unsafe {
        let mut hkey = HKEY::default();
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            w!("Software\\RustRAMDisk"),
            0,
            KEY_READ,
            &mut hkey,
        )
        .is_ok()
        {
            let read_string = |val_name: PCWSTR| -> Option<String> {
                let mut buf = [0u16; 512];
                let mut len = (buf.len() * 2) as u32;
                if RegQueryValueExW(
                    hkey,
                    val_name,
                    None,
                    None,
                    Some(buf.as_mut_ptr() as *mut u8),
                    Some(&mut len),
                )
                .is_ok()
                {
                    let char_len = (len / 2).saturating_sub(1) as usize;
                    Some(String::from_utf16_lossy(&buf[..char_len]))
                } else {
                    None
                }
            };

            if let Some(m) = read_string(w!("DriveLetter")) {
                if !m.is_empty() {
                    config.mount_point = m;
                }
            }
            if let Some(s) = read_string(w!("Size")) {
                if !s.is_empty() {
                    config.size = s;
                }
            }
            if let Some(c) = read_string(w!("Compress")) {
                if !c.is_empty() {
                    config.compress = c;
                }
            }
            if let Some(i) = read_string(w!("ImagePath")) {
                if !i.is_empty() {
                    config.image_path = Some(i);
                }
            }
            if let Some(l) = read_string(w!("Language")) {
                if !l.is_empty() {
                    config.language = Some(l);
                }
            }
            if let Some(d) = read_string(w!("AutoCreateDirs")) {
                config.auto_create_dirs = d
                    .split([';', ',', '\n', '\r'])
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty())
                    .collect();
            }

            let mut auto_dw = 0u32;
            let mut auto_len = 4u32;
            if RegQueryValueExW(
                hkey,
                w!("AutoStart"),
                None,
                None,
                Some(&mut auto_dw as *mut u32 as *mut u8),
                Some(&mut auto_len),
            )
            .is_ok()
            {
                config.auto_start = auto_dw == 1;
            }

            let _ = RegCloseKey(hkey);
        }
    }

    config
}

/// 儲存配置至登錄檔 (HKCU\Software\RustRAMDisk) 及全域 ServiceConfig (ProgramData)
pub fn save_config_to_registry(config: &SettingsConfig) {
    // 1. 同步儲存至 ServiceConfig (C:\ProgramData\RustRamDisk\config.json)
    let svc_cfg: ServiceConfig = config.clone().into();
    let _ = svc_cfg.save();

    unsafe {
        let mut hkey = HKEY::default();
        if RegCreateKeyExW(
            HKEY_CURRENT_USER,
            w!("Software\\RustRAMDisk"),
            0,
            PCWSTR::null(),
            REG_OPTION_NON_VOLATILE,
            KEY_WRITE,
            None,
            &mut hkey,
            None,
        )
        .is_ok()
        {
            let write_string = |val_name: PCWSTR, s: &str| {
                let wide: Vec<u16> = s.encode_utf16().chain(std::iter::once(0)).collect();
                let _ = RegSetValueExW(
                    hkey,
                    val_name,
                    0,
                    REG_SZ,
                    Some(std::slice::from_raw_parts(
                        wide.as_ptr() as *const u8,
                        wide.len() * 2,
                    )),
                );
            };

            write_string(w!("DriveLetter"), &config.mount_point);
            write_string(w!("Size"), &config.size);
            write_string(w!("Compress"), &config.compress);
            if let Some(ref img) = config.image_path {
                write_string(w!("ImagePath"), img);
            } else {
                write_string(w!("ImagePath"), "");
            }
            if let Some(ref lang) = config.language {
                write_string(w!("Language"), lang);
            }
            let dirs_joined = config.auto_create_dirs.join(";");
            write_string(w!("AutoCreateDirs"), &dirs_joined);

            let auto_dw: u32 = if config.auto_start { 1 } else { 0 };
            let _ = RegSetValueExW(
                hkey,
                w!("AutoStart"),
                0,
                REG_DWORD,
                Some(std::slice::from_raw_parts(
                    &auto_dw as *const u32 as *const u8,
                    4,
                )),
            );

            let _ = RegCloseKey(hkey);
        }

        // 開機自動啟動註冊 (登錄檔 Run：讓 Systray 在使用者登入時常駐顯示)
        let mut run_key = HKEY::default();
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run"),
            0,
            KEY_WRITE,
            &mut run_key,
        )
        .is_ok()
        {
            if config.auto_start {
                if let Ok(exe) = std::env::current_exe() {
                    let cmd = format!("\"{}\" --tray", exe.display());
                    let wide_cmd: Vec<u16> =
                        cmd.encode_utf16().chain(std::iter::once(0)).collect();
                    let _ = RegSetValueExW(
                        run_key,
                        w!("RustRAMDisk"),
                        0,
                        REG_SZ,
                        Some(std::slice::from_raw_parts(
                            wide_cmd.as_ptr() as *const u8,
                            wide_cmd.len() * 2,
                        )),
                    );
                }
            } else {
                let _ = RegDeleteValueW(run_key, w!("RustRAMDisk"));
            }
            let _ = RegCloseKey(run_key);
        }
    }
}

/// 載入應用程式視窗圖示 (優先自模組之 PE 資源 ID 1 載入大圖示與小圖示)
///
/// # Safety
///
/// `h_instance` 必須為有效的 Win32 模組控制代碼（或空指標，函式會提前回傳 `(None, None)`）。
pub unsafe fn load_app_icons(h_instance: HINSTANCE) -> (Option<HICON>, Option<HICON>) {
    if h_instance.0.is_null() {
        return (None, None);
    }

    let big = LoadImageW(
        h_instance,
        PCWSTR(1 as _),
        IMAGE_ICON,
        GetSystemMetrics(SM_CXICON),
        GetSystemMetrics(SM_CYICON),
        LR_DEFAULTCOLOR | LR_SHARED,
    )
    .ok()
    .map(|h| HICON(h.0));

    let small = LoadImageW(
        h_instance,
        PCWSTR(1 as _),
        IMAGE_ICON,
        GetSystemMetrics(SM_CXSMICON),
        GetSystemMetrics(SM_CYSMICON),
        LR_DEFAULTCOLOR | LR_SHARED,
    )
    .ok()
    .map(|h| HICON(h.0));

    let fallback_big = big.or_else(|| LoadIconW(h_instance, PCWSTR(1 as _)).ok());
    let fallback_small = small.or(fallback_big);

    (fallback_big, fallback_small)
}

/// 註冊設定視窗類別
fn ensure_class_registered() {
    if CLASS_REGISTERED.load(Ordering::SeqCst) {
        return;
    }

    unsafe {
        let h_instance = match GetModuleHandleW(None) {
            Ok(h) => HINSTANCE(h.0 as _),
            Err(_) => HINSTANCE(std::ptr::null_mut()),
        };
        let (icon_big, icon_sm) = load_app_icons(h_instance);

        let class_name = w!("RustRAMDisk_SettingsWindowClass");
        let brush = GetSysColorBrush(SYS_COLOR_INDEX(15)); // COLOR_BTNFACE = 15
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(settings_wndproc),
            hInstance: h_instance,
            hIcon: icon_big.unwrap_or_default(),
            hIconSm: icon_sm.unwrap_or_default(),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            hbrBackground: brush,
            lpszClassName: class_name,
            ..Default::default()
        };
        let _ = RegisterClassExW(&wc);
        CLASS_REGISTERED.store(true, Ordering::SeqCst);
    }
}

/// 顯示或聚焦設定對話視窗
pub fn show_settings_window(host_hwnd: HWND, current_config: &SettingsConfig) {
    ensure_class_registered();

    {
        let mut host_guard = HOST_WINDOW.lock().unwrap();
        *host_guard = Some(SendHwnd(host_hwnd));
    }

    let mut win_guard = CURRENT_SETTINGS_WINDOW.lock().unwrap();
    if let Some(send_h) = *win_guard {
        if unsafe { IsWindow(send_h.0) }.as_bool() {
            unsafe {
                let _ = ShowWindow(send_h.0, SW_SHOW);
                let _ = SetForegroundWindow(send_h.0);
                let _ = BringWindowToTop(send_h.0);
            }
            return;
        }
    }

    let lang = Language::from_str_opt(current_config.language.as_deref());

    unsafe {
        let h_instance = match GetModuleHandleW(None) {
            Ok(h) => HINSTANCE(h.0 as _),
            Err(_) => HINSTANCE(std::ptr::null_mut()),
        };

        let screen_w = GetSystemMetrics(SM_CXSCREEN);
        let screen_h = GetSystemMetrics(SM_CYSCREEN);
        let width = 530;
        let height = 660;
        let x = (screen_w - width) / 2;
        let y = (screen_h - height) / 2;

        let wide_title: Vec<u16> = lang.ui_window_title().encode_utf16().chain(std::iter::once(0)).collect();
        let hwnd = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            w!("RustRAMDisk_SettingsWindowClass"),
            PCWSTR(wide_title.as_ptr()),
            WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX,
            x,
            y,
            width,
            height,
            HWND(std::ptr::null_mut()),
            None,
            h_instance,
            None,
        )
        .ok();

        if let Some(h) = hwnd {
            *win_guard = Some(SendHwnd(h));

            // 明確發送 WM_SETICON 確保視窗標題列小圖示與工作列大圖示完整顯示
            let (icon_big, icon_sm) = load_app_icons(h_instance);
            if let Some(icon) = icon_big {
                let _ = SendMessageW(h, WM_SETICON, WPARAM(ICON_BIG as usize), LPARAM(icon.0 as isize));
            }
            if let Some(icon) = icon_sm {
                let _ = SendMessageW(h, WM_SETICON, WPARAM(ICON_SMALL as usize), LPARAM(icon.0 as isize));
            }

            init_controls(h, current_config);
            let _ = ShowWindow(h, SW_SHOW);
            let _ = SetForegroundWindow(h);
        }
    }
}

unsafe fn create_font(size: i32, bold: bool) -> HFONT {
    let font_name: Vec<u16> = "Microsoft JhengHei UI\0".encode_utf16().collect();
    CreateFontW(
        size,
        0,
        0,
        0,
        if bold { FW_BOLD.0 as i32 } else { FW_NORMAL.0 as i32 },
        0,
        0,
        0,
        DEFAULT_CHARSET.0 as u32,
        OUT_DEFAULT_PRECIS.0 as u32,
        CLIP_DEFAULT_PRECIS.0 as u32,
        CLEARTYPE_QUALITY.0 as u32,
        (DEFAULT_PITCH.0 | FF_DONTCARE.0) as u32,
        PCWSTR(font_name.as_ptr()),
    )
}

fn get_service_status_text(lang: Language) -> String {
    match service::query_status() {
        Ok(ServiceState::Running) => lang.ui_svc_running().to_string(),
        Ok(ServiceState::Stopped) => lang.ui_svc_stopped().to_string(),
        Ok(ServiceState::NotInstalled) => lang.ui_svc_not_installed().to_string(),
        Ok(other) => format!("🔵 {}", other),
        Err(e) => format!("⚠️ {}", e),
    }
}

unsafe fn update_service_labels(hwnd: HWND, lang: Language) {
    if let Ok(st) = GetDlgItem(hwnd, ID_SVC_STATUS_LABEL as _) {
        let text = get_service_status_text(lang);
        let wide: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
        let _ = SetWindowTextW(st, PCWSTR(wide.as_ptr()));
    }
}

unsafe fn init_controls(hwnd: HWND, config: &SettingsConfig) {
    let lang = Language::from_str_opt(config.language.as_deref());
    let font = create_font(16, false);
    let bold_font = create_font(16, true);

    let set_ctrl_font = |hctrl: HWND, is_bold: bool| {
        let f = if is_bold { bold_font } else { font };
        SendMessageW(hctrl, WM_SETFONT, WPARAM(f.0 as usize), LPARAM(1));
    };

    // 1. GroupBox: 目前磁碟與服務狀態
    let wide_gb1: Vec<u16> = lang.ui_gb_status().encode_utf16().chain(std::iter::once(0)).collect();
    let gb1 = CreateWindowExW(
        WINDOW_EX_STYLE::default(),
        w!("BUTTON"),
        PCWSTR(wide_gb1.as_ptr()),
        WS_CHILD | WS_VISIBLE | WINDOW_STYLE(BS_GROUPBOX as u32),
        15,
        10,
        485,
        75,
        hwnd,
        None,
        HINSTANCE(std::ptr::null_mut()),
        None,
    )
    .unwrap_or_default();
    set_ctrl_font(gb1, true);

    let status_text = lang.ui_status_text(&config.mount_point, &config.size, &config.compress);
    let wide_status: Vec<u16> = status_text.encode_utf16().chain(std::iter::once(0)).collect();
    let st1 = CreateWindowExW(
        WINDOW_EX_STYLE::default(),
        w!("STATIC"),
        PCWSTR(wide_status.as_ptr()),
        WS_CHILD | WS_VISIBLE,
        30,
        32,
        455,
        42,
        hwnd,
        HMENU(ID_STATUS_LABEL as _),
        HINSTANCE(std::ptr::null_mut()),
        None,
    )
    .unwrap_or_default();
    set_ctrl_font(st1, false);

    // 2. GroupBox: 虛擬磁碟參數配置
    let wide_gb2: Vec<u16> = lang.ui_gb_config().encode_utf16().chain(std::iter::once(0)).collect();
    let gb2 = CreateWindowExW(
        WINDOW_EX_STYLE::default(),
        w!("BUTTON"),
        PCWSTR(wide_gb2.as_ptr()),
        WS_CHILD | WS_VISIBLE | WINDOW_STYLE(BS_GROUPBOX as u32),
        15,
        95,
        485,
        315,
        hwnd,
        None,
        HINSTANCE(std::ptr::null_mut()),
        None,
    )
    .unwrap_or_default();
    set_ctrl_font(gb2, true);

    // 磁碟機代號
    let wide_lbl_drv: Vec<u16> = lang.ui_lbl_drive().encode_utf16().chain(std::iter::once(0)).collect();
    let lbl_drv = CreateWindowExW(
        WINDOW_EX_STYLE::default(),
        w!("STATIC"),
        PCWSTR(wide_lbl_drv.as_ptr()),
        WS_CHILD | WS_VISIBLE,
        30,
        122,
        135,
        22,
        hwnd,
        None,
        HINSTANCE(std::ptr::null_mut()),
        None,
    )
    .unwrap_or_default();
    set_ctrl_font(lbl_drv, false);

    let cb_drv = CreateWindowExW(
        WINDOW_EX_STYLE::default(),
        w!("COMBOBOX"),
        PCWSTR::null(),
        WS_CHILD | WS_VISIBLE | WS_VSCROLL | WINDOW_STYLE(CBS_DROPDOWNLIST as u32),
        175,
        120,
        295,
        200,
        hwnd,
        HMENU(ID_DRIVE_COMBO as _),
        HINSTANCE(std::ptr::null_mut()),
        None,
    )
    .unwrap_or_default();
    set_ctrl_font(cb_drv, false);

    let letters = ["R:", "S:", "T:", "U:", "V:", "W:", "X:", "Y:", "Z:", "A:", "B:"];
    let mut selected_drv_idx = 0;
    for (i, &l) in letters.iter().enumerate() {
        let wide: Vec<u16> = l.encode_utf16().chain(std::iter::once(0)).collect();
        SendMessageW(cb_drv, CB_ADDSTRING, WPARAM(0), LPARAM(wide.as_ptr() as _));
        if l.eq_ignore_ascii_case(&config.mount_point) {
            selected_drv_idx = i;
        }
    }
    SendMessageW(cb_drv, CB_SETCURSEL, WPARAM(selected_drv_idx), LPARAM(0));

    // 磁碟容量
    let wide_lbl_sz: Vec<u16> = lang.ui_lbl_size().encode_utf16().chain(std::iter::once(0)).collect();
    let lbl_sz = CreateWindowExW(
        WINDOW_EX_STYLE::default(),
        w!("STATIC"),
        PCWSTR(wide_lbl_sz.as_ptr()),
        WS_CHILD | WS_VISIBLE,
        30,
        155,
        135,
        22,
        hwnd,
        None,
        HINSTANCE(std::ptr::null_mut()),
        None,
    )
    .unwrap_or_default();
    set_ctrl_font(lbl_sz, false);

    let cb_sz = CreateWindowExW(
        WINDOW_EX_STYLE::default(),
        w!("COMBOBOX"),
        PCWSTR::null(),
        WS_CHILD | WS_VISIBLE | WS_VSCROLL | WINDOW_STYLE(CBS_DROPDOWN as u32),
        175,
        152,
        295,
        200,
        hwnd,
        HMENU(ID_SIZE_COMBO as _),
        HINSTANCE(std::ptr::null_mut()),
        None,
    )
    .unwrap_or_default();
    set_ctrl_font(cb_sz, false);

    let sizes = ["512M", "1G", "2G", "4G", "8G", "10G", "16G", "32G", "64G"];
    let mut selected_sz_idx = 2; // default 2G
    for (i, &s) in sizes.iter().enumerate() {
        let wide: Vec<u16> = s.encode_utf16().chain(std::iter::once(0)).collect();
        SendMessageW(cb_sz, CB_ADDSTRING, WPARAM(0), LPARAM(wide.as_ptr() as _));
        if s.eq_ignore_ascii_case(&config.size) {
            selected_sz_idx = i;
        }
    }
    SendMessageW(cb_sz, CB_SETCURSEL, WPARAM(selected_sz_idx), LPARAM(0));

    // 壓縮模式
    let wide_lbl_cp: Vec<u16> = lang.ui_lbl_compress().encode_utf16().chain(std::iter::once(0)).collect();
    let lbl_cp = CreateWindowExW(
        WINDOW_EX_STYLE::default(),
        w!("STATIC"),
        PCWSTR(wide_lbl_cp.as_ptr()),
        WS_CHILD | WS_VISIBLE,
        30,
        188,
        135,
        22,
        hwnd,
        None,
        HINSTANCE(std::ptr::null_mut()),
        None,
    )
    .unwrap_or_default();
    set_ctrl_font(lbl_cp, false);

    let cb_cp = CreateWindowExW(
        WINDOW_EX_STYLE::default(),
        w!("COMBOBOX"),
        PCWSTR::null(),
        WS_CHILD | WS_VISIBLE | WINDOW_STYLE(CBS_DROPDOWNLIST as u32),
        175,
        185,
        295,
        120,
        hwnd,
        HMENU(ID_COMPRESS_COMBO as _),
        HINSTANCE(std::ptr::null_mut()),
        None,
    )
    .unwrap_or_default();
    set_ctrl_font(cb_cp, false);

    let wide_lz4: Vec<u16> = if lang == Language::ZhTw {
        "LZ4 (即時透明壓縮 - 推薦)\0".encode_utf16().collect()
    } else {
        "LZ4 (Transparent Compression - Recommended)\0".encode_utf16().collect()
    };
    let wide_none: Vec<u16> = if lang == Language::ZhTw {
        "None (無壓縮 - 原始未壓縮記憶體)\0".encode_utf16().collect()
    } else {
        "None (No Compression - Raw In-Memory)\0".encode_utf16().collect()
    };
    SendMessageW(cb_cp, CB_ADDSTRING, WPARAM(0), LPARAM(wide_lz4.as_ptr() as _));
    SendMessageW(cb_cp, CB_ADDSTRING, WPARAM(0), LPARAM(wide_none.as_ptr() as _));
    let comp_idx = if config.compress.eq_ignore_ascii_case("none") { 1 } else { 0 };
    SendMessageW(cb_cp, CB_SETCURSEL, WPARAM(comp_idx), LPARAM(0));

    // 快照映像檔路徑
    let wide_lbl_img: Vec<u16> = lang.ui_lbl_image().encode_utf16().chain(std::iter::once(0)).collect();
    let lbl_img = CreateWindowExW(
        WINDOW_EX_STYLE::default(),
        w!("STATIC"),
        PCWSTR(wide_lbl_img.as_ptr()),
        WS_CHILD | WS_VISIBLE,
        30,
        221,
        135,
        22,
        hwnd,
        None,
        HINSTANCE(std::ptr::null_mut()),
        None,
    )
    .unwrap_or_default();
    set_ctrl_font(lbl_img, false);

    let default_img = config.image_path.clone().unwrap_or_default();
    let wide_def_img: Vec<u16> = default_img.encode_utf16().chain(std::iter::once(0)).collect();
    let ed_img = CreateWindowExW(
        WINDOW_EX_STYLE::default(),
        w!("EDIT"),
        PCWSTR(wide_def_img.as_ptr()),
        WS_CHILD | WS_VISIBLE | WS_BORDER | WINDOW_STYLE(ES_AUTOHSCROLL as u32),
        175,
        218,
        215,
        24,
        hwnd,
        HMENU(ID_IMAGE_EDIT as _),
        HINSTANCE(std::ptr::null_mut()),
        None,
    )
    .unwrap_or_default();
    set_ctrl_font(ed_img, false);

    let wide_btn_browse: Vec<u16> = lang.ui_btn_browse().encode_utf16().chain(std::iter::once(0)).collect();
    let btn_browse = CreateWindowExW(
        WINDOW_EX_STYLE::default(),
        w!("BUTTON"),
        PCWSTR(wide_btn_browse.as_ptr()),
        WS_CHILD | WS_VISIBLE | WINDOW_STYLE(BS_PUSHBUTTON as u32),
        400,
        217,
        70,
        26,
        hwnd,
        HMENU(ID_BROWSE_BTN as _),
        HINSTANCE(std::ptr::null_mut()),
        None,
    )
    .unwrap_or_default();
    set_ctrl_font(btn_browse, false);

    // 介面語言 (Language)
    let wide_lbl_lang: Vec<u16> = lang.ui_lbl_lang().encode_utf16().chain(std::iter::once(0)).collect();
    let lbl_lang = CreateWindowExW(
        WINDOW_EX_STYLE::default(),
        w!("STATIC"),
        PCWSTR(wide_lbl_lang.as_ptr()),
        WS_CHILD | WS_VISIBLE,
        30,
        253,
        135,
        22,
        hwnd,
        None,
        HINSTANCE(std::ptr::null_mut()),
        None,
    )
    .unwrap_or_default();
    set_ctrl_font(lbl_lang, false);

    let cb_lang = CreateWindowExW(
        WINDOW_EX_STYLE::default(),
        w!("COMBOBOX"),
        PCWSTR::null(),
        WS_CHILD | WS_VISIBLE | WINDOW_STYLE(CBS_DROPDOWNLIST as u32),
        175,
        250,
        295,
        120,
        hwnd,
        HMENU(ID_LANG_COMBO as _),
        HINSTANCE(std::ptr::null_mut()),
        None,
    )
    .unwrap_or_default();
    set_ctrl_font(cb_lang, false);

    let wide_zh: Vec<u16> = "繁體中文 (Traditional Chinese)\0".encode_utf16().collect();
    let wide_en: Vec<u16> = "English\0".encode_utf16().collect();
    SendMessageW(cb_lang, CB_ADDSTRING, WPARAM(0), LPARAM(wide_zh.as_ptr() as _));
    SendMessageW(cb_lang, CB_ADDSTRING, WPARAM(0), LPARAM(wide_en.as_ptr() as _));
    let lang_cur_idx = if lang == Language::En { 1 } else { 0 };
    SendMessageW(cb_lang, CB_SETCURSEL, WPARAM(lang_cur_idx), LPARAM(0));

    // 自動建立目錄 (Auto Create Directories)
    let wide_lbl_dirs: Vec<u16> = lang.ui_lbl_autodirs().encode_utf16().chain(std::iter::once(0)).collect();
    let lbl_dirs = CreateWindowExW(
        WINDOW_EX_STYLE::default(),
        w!("STATIC"),
        PCWSTR(wide_lbl_dirs.as_ptr()),
        WS_CHILD | WS_VISIBLE,
        30,
        284,
        140,
        22,
        hwnd,
        None,
        HINSTANCE(std::ptr::null_mut()),
        None,
    )
    .unwrap_or_default();
    set_ctrl_font(lbl_dirs, false);

    let default_dirs = config.auto_create_dirs.join("; ");
    let wide_def_dirs: Vec<u16> = default_dirs.encode_utf16().chain(std::iter::once(0)).collect();
    let ed_dirs = CreateWindowExW(
        WINDOW_EX_STYLE::default(),
        w!("EDIT"),
        PCWSTR(wide_def_dirs.as_ptr()),
        WS_CHILD | WS_VISIBLE | WS_BORDER | WINDOW_STYLE(ES_AUTOHSCROLL as u32),
        175,
        282,
        295,
        24,
        hwnd,
        HMENU(ID_AUTODIRS_EDIT as _),
        HINSTANCE(std::ptr::null_mut()),
        None,
    )
    .unwrap_or_default();
    set_ctrl_font(ed_dirs, false);

    // 開機自動啟動 Checkbox
    let wide_chk_boot: Vec<u16> = lang.ui_chk_autostart().encode_utf16().chain(std::iter::once(0)).collect();
    let chk_boot = CreateWindowExW(
        WINDOW_EX_STYLE::default(),
        w!("BUTTON"),
        PCWSTR(wide_chk_boot.as_ptr()),
        WS_CHILD | WS_VISIBLE | WINDOW_STYLE(BS_AUTOCHECKBOX as u32),
        30,
        316,
        440,
        24,
        hwnd,
        HMENU(ID_AUTOSTART_CHECK as _),
        HINSTANCE(std::ptr::null_mut()),
        None,
    )
    .unwrap_or_default();
    set_ctrl_font(chk_boot, false);
    if config.auto_start {
        SendMessageW(chk_boot, BM_SETCHECK, WPARAM(1), LPARAM(0));
    }

    // 提示說明
    let wide_lbl_note: Vec<u16> = lang.ui_lbl_note().encode_utf16().chain(std::iter::once(0)).collect();
    let lbl_note = CreateWindowExW(
        WINDOW_EX_STYLE::default(),
        w!("STATIC"),
        PCWSTR(wide_lbl_note.as_ptr()),
        WS_CHILD | WS_VISIBLE,
        30,
        346,
        440,
        50,
        hwnd,
        None,
        HINSTANCE(std::ptr::null_mut()),
        None,
    )
    .unwrap_or_default();
    set_ctrl_font(lbl_note, false);

    // 3. GroupBox: Windows 系統服務管理 (Service Management)
    let wide_gb3: Vec<u16> = lang.ui_gb_service().encode_utf16().chain(std::iter::once(0)).collect();
    let gb3 = CreateWindowExW(
        WINDOW_EX_STYLE::default(),
        w!("BUTTON"),
        PCWSTR(wide_gb3.as_ptr()),
        WS_CHILD | WS_VISIBLE | WINDOW_STYLE(BS_GROUPBOX as u32),
        15,
        420,
        485,
        140,
        hwnd,
        None,
        HINSTANCE(std::ptr::null_mut()),
        None,
    )
    .unwrap_or_default();
    set_ctrl_font(gb3, true);

    let svc_text = get_service_status_text(lang);
    let wide_svc_text: Vec<u16> = svc_text.encode_utf16().chain(std::iter::once(0)).collect();
    let lbl_svc = CreateWindowExW(
        WINDOW_EX_STYLE::default(),
        w!("STATIC"),
        PCWSTR(wide_svc_text.as_ptr()),
        WS_CHILD | WS_VISIBLE,
        30,
        443,
        455,
        26,
        hwnd,
        HMENU(ID_SVC_STATUS_LABEL as _),
        HINSTANCE(std::ptr::null_mut()),
        None,
    )
    .unwrap_or_default();
    set_ctrl_font(lbl_svc, false);

    // 服務操作按鈕列
    let wide_btn_svc_install: Vec<u16> = lang.ui_btn_svc_install().encode_utf16().chain(std::iter::once(0)).collect();
    let btn_svc_install = CreateWindowExW(
        WINDOW_EX_STYLE::default(),
        w!("BUTTON"),
        PCWSTR(wide_btn_svc_install.as_ptr()),
        WS_CHILD | WS_VISIBLE | WINDOW_STYLE(BS_PUSHBUTTON as u32),
        30,
        475,
        140,
        32,
        hwnd,
        HMENU(ID_SVC_INSTALL_START_BTN as _),
        HINSTANCE(std::ptr::null_mut()),
        None,
    )
    .unwrap_or_default();
    set_ctrl_font(btn_svc_install, true);

    let wide_btn_svc_start: Vec<u16> = lang.ui_btn_svc_start().encode_utf16().chain(std::iter::once(0)).collect();
    let btn_svc_start = CreateWindowExW(
        WINDOW_EX_STYLE::default(),
        w!("BUTTON"),
        PCWSTR(wide_btn_svc_start.as_ptr()),
        WS_CHILD | WS_VISIBLE | WINDOW_STYLE(BS_PUSHBUTTON as u32),
        180,
        475,
        95,
        32,
        hwnd,
        HMENU(ID_SVC_START_BTN as _),
        HINSTANCE(std::ptr::null_mut()),
        None,
    )
    .unwrap_or_default();
    set_ctrl_font(btn_svc_start, false);

    let wide_btn_svc_stop: Vec<u16> = lang.ui_btn_svc_stop().encode_utf16().chain(std::iter::once(0)).collect();
    let btn_svc_stop = CreateWindowExW(
        WINDOW_EX_STYLE::default(),
        w!("BUTTON"),
        PCWSTR(wide_btn_svc_stop.as_ptr()),
        WS_CHILD | WS_VISIBLE | WINDOW_STYLE(BS_PUSHBUTTON as u32),
        285,
        475,
        95,
        32,
        hwnd,
        HMENU(ID_SVC_STOP_BTN as _),
        HINSTANCE(std::ptr::null_mut()),
        None,
    )
    .unwrap_or_default();
    set_ctrl_font(btn_svc_stop, false);

    let wide_btn_svc_uninst: Vec<u16> = lang.ui_btn_svc_uninstall().encode_utf16().chain(std::iter::once(0)).collect();
    let btn_svc_uninst = CreateWindowExW(
        WINDOW_EX_STYLE::default(),
        w!("BUTTON"),
        PCWSTR(wide_btn_svc_uninst.as_ptr()),
        WS_CHILD | WS_VISIBLE | WINDOW_STYLE(BS_PUSHBUTTON as u32),
        390,
        475,
        95,
        32,
        hwnd,
        HMENU(ID_SVC_UNINSTALL_BTN as _),
        HINSTANCE(std::ptr::null_mut()),
        None,
    )
    .unwrap_or_default();
    set_ctrl_font(btn_svc_uninst, false);

    let wide_lbl_svc_hint: Vec<u16> = lang.ui_lbl_svc_hint().encode_utf16().chain(std::iter::once(0)).collect();
    let lbl_svc_hint = CreateWindowExW(
        WINDOW_EX_STYLE::default(),
        w!("STATIC"),
        PCWSTR(wide_lbl_svc_hint.as_ptr()),
        WS_CHILD | WS_VISIBLE,
        30,
        518,
        455,
        22,
        hwnd,
        None,
        HINSTANCE(std::ptr::null_mut()),
        None,
    )
    .unwrap_or_default();
    set_ctrl_font(lbl_svc_hint, false);

    // 4. 底部按鈕區
    let wide_btn_apply: Vec<u16> = lang.ui_btn_apply().encode_utf16().chain(std::iter::once(0)).collect();
    let btn_apply = CreateWindowExW(
        WINDOW_EX_STYLE::default(),
        w!("BUTTON"),
        PCWSTR(wide_btn_apply.as_ptr()),
        WS_CHILD | WS_VISIBLE | WINDOW_STYLE(BS_DEFPUSHBUTTON as u32),
        260,
        580,
        140,
        36,
        hwnd,
        HMENU(ID_APPLY_BTN as _),
        HINSTANCE(std::ptr::null_mut()),
        None,
    )
    .unwrap_or_default();
    set_ctrl_font(btn_apply, true);

    let wide_btn_cancel: Vec<u16> = lang.ui_btn_cancel().encode_utf16().chain(std::iter::once(0)).collect();
    let btn_cancel = CreateWindowExW(
        WINDOW_EX_STYLE::default(),
        w!("BUTTON"),
        PCWSTR(wide_btn_cancel.as_ptr()),
        WS_CHILD | WS_VISIBLE | WINDOW_STYLE(BS_PUSHBUTTON as u32),
        410,
        580,
        90,
        36,
        hwnd,
        HMENU(ID_CANCEL_BTN as _),
        HINSTANCE(std::ptr::null_mut()),
        None,
    )
    .unwrap_or_default();
    set_ctrl_font(btn_cancel, false);
}

unsafe fn read_current_dialog_config(hwnd: HWND) -> SettingsConfig {
    let cb_drv = GetDlgItem(hwnd, ID_DRIVE_COMBO as _).unwrap_or_default();
    let mut drv_buf = [0u16; 32];
    let cur_drv = SendMessageW(cb_drv, CB_GETCURSEL, WPARAM(0), LPARAM(0)).0 as usize;
    SendMessageW(
        cb_drv,
        CB_GETLBTEXT,
        WPARAM(cur_drv),
        LPARAM(drv_buf.as_mut_ptr() as _),
    );
    let drv_len = drv_buf.iter().position(|&c| c == 0).unwrap_or(drv_buf.len());
    let mut drive_str = String::from_utf16_lossy(&drv_buf[..drv_len]).trim().to_string();
    if drive_str.is_empty() {
        drive_str = "R:".to_string();
    }

    let cb_sz = GetDlgItem(hwnd, ID_SIZE_COMBO as _).unwrap_or_default();
    let mut sz_buf = [0u16; 64];
    let cur_sz = SendMessageW(cb_sz, CB_GETCURSEL, WPARAM(0), LPARAM(0)).0 as usize;
    SendMessageW(
        cb_sz,
        CB_GETLBTEXT,
        WPARAM(cur_sz),
        LPARAM(sz_buf.as_mut_ptr() as _),
    );
    let sz_len = sz_buf.iter().position(|&c| c == 0).unwrap_or(sz_buf.len());
    let mut size_str = String::from_utf16_lossy(&sz_buf[..sz_len]).trim().to_string();
    if size_str.is_empty() {
        size_str = "2G".to_string();
    }

    let cb_cp = GetDlgItem(hwnd, ID_COMPRESS_COMBO as _).unwrap_or_default();
    let cur_cp = SendMessageW(cb_cp, CB_GETCURSEL, WPARAM(0), LPARAM(0)).0;
    let compress_str = if cur_cp == 1 { "none".to_string() } else { "lz4".to_string() };

    let cb_lang = GetDlgItem(hwnd, ID_LANG_COMBO as _).unwrap_or_default();
    let cur_lang = SendMessageW(cb_lang, CB_GETCURSEL, WPARAM(0), LPARAM(0)).0;
    let lang_str = if cur_lang == 1 { "en".to_string() } else { "zh-TW".to_string() };

    let ed_img = GetDlgItem(hwnd, ID_IMAGE_EDIT as _).unwrap_or_default();
    let mut img_buf = [0u16; 1024];
    GetWindowTextW(ed_img, &mut img_buf);
    let img_len = img_buf.iter().position(|&c| c == 0).unwrap_or(img_buf.len());
    let raw_img = String::from_utf16_lossy(&img_buf[..img_len]).trim().to_string();
    let image_opt = if raw_img.is_empty() { None } else { Some(raw_img) };

    let ed_dirs = GetDlgItem(hwnd, ID_AUTODIRS_EDIT as _).unwrap_or_default();
    let mut dirs_buf = [0u16; 1024];
    GetWindowTextW(ed_dirs, &mut dirs_buf);
    let dirs_len = dirs_buf.iter().position(|&c| c == 0).unwrap_or(dirs_buf.len());
    let raw_dirs = String::from_utf16_lossy(&dirs_buf[..dirs_len]);
    let auto_dirs: Vec<String> = raw_dirs
        .split([';', ',', '\n', '\r'])
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();

    let chk = GetDlgItem(hwnd, ID_AUTOSTART_CHECK as _).unwrap_or_default();
    let is_checked = SendMessageW(chk, BM_GETCHECK, WPARAM(0), LPARAM(0)).0 == 1;

    SettingsConfig {
        mount_point: drive_str,
        size: size_str,
        compress: compress_str,
        image_path: image_opt,
        auto_start: is_checked,
        language: Some(lang_str),
        auto_create_dirs: auto_dirs,
    }
}

unsafe extern "system" fn settings_wndproc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_COMMAND => {
            let ctrl_id = (wparam.0 & 0xffff) as u16;
            let current_cfg = read_current_dialog_config(hwnd);
            let lang = Language::from_str_opt(current_cfg.language.as_deref());

            match ctrl_id {
                ID_BROWSE_BTN => {
                    let mut file_buf = [0u16; 1024];
                    let filter: Vec<u16> =
                        "RAM Disk 映像檔 (*.img)\0*.img\0所有檔案 (*.*)\0*.*\0\0"
                            .encode_utf16()
                            .collect();
                    let title: Vec<u16> = "選擇 RAM Disk 快照映像檔儲存路徑\0".encode_utf16().collect();
                    let def_ext: Vec<u16> = "img\0".encode_utf16().collect();

                    let mut ofn = OPENFILENAMEW {
                        lStructSize: std::mem::size_of::<OPENFILENAMEW>() as u32,
                        hwndOwner: hwnd,
                        lpstrFilter: PCWSTR(filter.as_ptr()),
                        lpstrFile: PWSTR(file_buf.as_mut_ptr()),
                        nMaxFile: file_buf.len() as u32,
                        lpstrTitle: PCWSTR(title.as_ptr()),
                        Flags: OFN_EXPLORER | OFN_PATHMUSTEXIST,
                        lpstrDefExt: PCWSTR(def_ext.as_ptr()),
                        ..Default::default()
                    };

                    if GetSaveFileNameW(&mut ofn).as_bool() {
                        let len = file_buf.iter().position(|&c| c == 0).unwrap_or(file_buf.len());
                        let path = String::from_utf16_lossy(&file_buf[..len]);
                        let wide_path: Vec<u16> =
                            path.encode_utf16().chain(std::iter::once(0)).collect();
                        if let Ok(ed) = GetDlgItem(hwnd, ID_IMAGE_EDIT as _) {
                            let _ = SetWindowTextW(ed, PCWSTR(wide_path.as_ptr()));
                        }
                    }
                }
                ID_SVC_INSTALL_START_BTN => {
                    let cfg = read_current_dialog_config(hwnd);
                    save_config_to_registry(&cfg);
                    let res: Result<(), String> = if !vfs::is_elevated() {
                        let mut args = vec![
                            "service", "install",
                            "-m", &cfg.mount_point,
                            "-s", &cfg.size,
                            "-c", &cfg.compress,
                        ];
                        if let Some(ref img) = cfg.image_path {
                            args.push("-i");
                            args.push(img);
                        }
                        if !cfg.auto_start {
                            args.push("--auto-start=false");
                        }
                        vfs::run_elevated_action(&args).map_err(|e| e.to_string())
                    } else {
                        let svc_cfg: ServiceConfig = cfg.into();
                        service::install(&svc_cfg, true).map_err(|e| e.to_string())
                    };

                    match res {
                        Ok(_) => {
                            let ok_msg = if lang == Language::ZhTw {
                                "Rust RAM Disk 系統服務已成功註冊並啟動！\n\n虛擬磁碟已常駐於系統，關閉此介面不影響磁碟運作。"
                            } else {
                                "Rust RAM Disk system service has been installed and started!\n\nVirtual disk is running in background; closing UI does not affect operation."
                            };
                            let wide_ok: Vec<u16> = ok_msg.encode_utf16().chain(std::iter::once(0)).collect();
                            let ok_title: Vec<u16> = if lang == Language::ZhTw { "服務已就緒\0" } else { "Service Ready\0" }.encode_utf16().collect();
                            MessageBoxW(
                                hwnd,
                                PCWSTR(wide_ok.as_ptr()),
                                PCWSTR(ok_title.as_ptr()),
                                MB_ICONINFORMATION | MB_OK,
                            );
                            if let Some(host) = *HOST_WINDOW.lock().unwrap() {
                                let _ = PostMessageW(host.0, WM_APP_SERVICE_STATE_CHANGED, WPARAM(0), LPARAM(0));
                            }
                        }
                        Err(e) => {
                            let err_msg = format!("啟動系統服務失敗: {}\n\n提示：請確認是否已通過 UAC 系統管理員授權。", e);
                            let wide_err: Vec<u16> = err_msg.encode_utf16().chain(std::iter::once(0)).collect();
                            MessageBoxW(hwnd, PCWSTR(wide_err.as_ptr()), w!("操作失敗"), MB_ICONERROR | MB_OK);
                        }
                    }
                    update_service_labels(hwnd, lang);
                }
                ID_SVC_START_BTN => {
                    let res: Result<(), String> = if !vfs::is_elevated() {
                        vfs::run_elevated_action(&["service", "start"]).map_err(|e| e.to_string())
                    } else {
                        service::start().map_err(|e| e.to_string())
                    };
                    match res {
                        Ok(_) => {
                            MessageBoxW(hwnd, w!("Rust RAM Disk 系統服務已成功啟動！"), w!("服務啟動"), MB_ICONINFORMATION | MB_OK);
                            if let Some(host) = *HOST_WINDOW.lock().unwrap() {
                                let _ = PostMessageW(host.0, WM_APP_SERVICE_STATE_CHANGED, WPARAM(0), LPARAM(0));
                            }
                        }
                        Err(e) => {
                            let err_msg = format!("啟動服務失敗: {}", e);
                            let wide_err: Vec<u16> = err_msg.encode_utf16().chain(std::iter::once(0)).collect();
                            MessageBoxW(hwnd, PCWSTR(wide_err.as_ptr()), w!("啟動失敗"), MB_ICONERROR | MB_OK);
                        }
                    }
                    update_service_labels(hwnd, lang);
                }
                ID_SVC_STOP_BTN => {
                    let res: Result<(), String> = if !vfs::is_elevated() {
                        vfs::run_elevated_action(&["service", "stop"]).map_err(|e| e.to_string())
                    } else {
                        service::stop().map_err(|e| e.to_string())
                    };
                    match res {
                        Ok(_) => {
                            MessageBoxW(hwnd, w!("Rust RAM Disk 系統服務已成功停止。"), w!("服務停止"), MB_ICONINFORMATION | MB_OK);
                            if let Some(host) = *HOST_WINDOW.lock().unwrap() {
                                let _ = PostMessageW(host.0, WM_APP_SERVICE_STATE_CHANGED, WPARAM(0), LPARAM(0));
                            }
                        }
                        Err(e) => {
                            let err_msg = format!("停止服務失敗: {}", e);
                            let wide_err: Vec<u16> = err_msg.encode_utf16().chain(std::iter::once(0)).collect();
                            MessageBoxW(hwnd, PCWSTR(wide_err.as_ptr()), w!("停止失敗"), MB_ICONERROR | MB_OK);
                        }
                    }
                    update_service_labels(hwnd, lang);
                }
                ID_SVC_UNINSTALL_BTN => {
                    let res: Result<(), String> = if !vfs::is_elevated() {
                        vfs::run_elevated_action(&["service", "uninstall"]).map_err(|e| e.to_string())
                    } else {
                        service::uninstall().map_err(|e| e.to_string())
                    };
                    match res {
                        Ok(_) => {
                            MessageBoxW(hwnd, w!("Rust RAM Disk 系統服務已成功卸載移除。"), w!("服務已卸載"), MB_ICONINFORMATION | MB_OK);
                            if let Some(host) = *HOST_WINDOW.lock().unwrap() {
                                let _ = PostMessageW(host.0, WM_APP_SERVICE_STATE_CHANGED, WPARAM(0), LPARAM(0));
                            }
                        }
                        Err(e) => {
                            let err_msg = format!("卸載服務失敗: {}", e);
                            let wide_err: Vec<u16> = err_msg.encode_utf16().chain(std::iter::once(0)).collect();
                            MessageBoxW(hwnd, PCWSTR(wide_err.as_ptr()), w!("卸載失敗"), MB_ICONERROR | MB_OK);
                        }
                    }
                    update_service_labels(hwnd, lang);
                }
                ID_APPLY_BTN => {
                    let new_config = read_current_dialog_config(hwnd);
                    save_config_to_registry(&new_config);

                    // 存入待套用 slot
                    {
                        let mut pending = PENDING_CONFIG.lock().unwrap();
                        *pending = Some(new_config);
                    }

                    // 通知 Host 視窗進行重新掛載或服務重啟
                    if let Some(host) = *HOST_WINDOW.lock().unwrap() {
                        let _ = PostMessageW(host.0, WM_APP_APPLY_SETTINGS, WPARAM(0), LPARAM(0));
                    }

                    let _ = ShowWindow(hwnd, SW_HIDE);
                }
                ID_CANCEL_BTN => {
                    let _ = ShowWindow(hwnd, SW_HIDE);
                }
                _ => {}
            }
            LRESULT(0)
        }
        WM_CLOSE => {
            let _ = ShowWindow(hwnd, SW_HIDE);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_load_app_icons_null_instance() {
        unsafe {
            let (big, sm) = load_app_icons(HINSTANCE(std::ptr::null_mut()));
            assert!(big.is_none());
            assert!(sm.is_none());
        }
    }

    #[test]
    #[cfg(windows)]
    fn test_load_app_icons_current_module() {
        unsafe {
            if let Ok(h) = GetModuleHandleW(None) {
                let h_instance = HINSTANCE(h.0 as _);
                // 即使在單元測試環境，載入函式亦能安全處理並回傳 Option，不引發例外
                let _ = load_app_icons(h_instance);
            }
        }
    }
}
