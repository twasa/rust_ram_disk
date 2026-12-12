use rust_ram_disk::i18n::Language;
use rust_ram_disk::ui::settings::{self, load_app_icons, SettingsConfig};
use windows::Win32::Foundation::{HINSTANCE, HWND};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{DestroyWindow, FindWindowW, IsWindow};

#[test]
#[cfg(windows)]
fn test_settings_window_icon_configuration() {
    unsafe {
        // 1. 測試 load_app_icons 在空指標時回傳 None
        let (null_big, null_sm) = load_app_icons(HINSTANCE(std::ptr::null_mut()));
        assert!(null_big.is_none());
        assert!(null_sm.is_none());

        // 2. 測試當前模組載入不拋出例外
        let h_module = GetModuleHandleW(None).unwrap();
        let h_instance = HINSTANCE(h_module.0 as _);
        let _ = load_app_icons(h_instance);

        // 3. 建立設定視窗並驗證
        let config = SettingsConfig {
            mount_point: "R:".to_string(),
            size: "2G".to_string(),
            compress: "lz4".to_string(),
            image_path: None,
            auto_start: false,
            language: Some("zh-TW".to_string()),
            auto_create_dirs: Vec::new(),
        };

        // 呼叫 show_settings_window
        settings::show_settings_window(HWND(std::ptr::null_mut()), &config);

        // 尋找視窗句柄（標題列精簡為 Rust RAM Disk v<version>）
        let expected_title = Language::ZhTw.ui_window_title();
        assert!(expected_title.starts_with("Rust RAM Disk v"));
        let wide_title: Vec<u16> = expected_title
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        let hwnd = FindWindowW(
            windows::core::w!("RustRAMDisk_SettingsWindowClass"),
            windows::core::PCWSTR(wide_title.as_ptr()),
        )
        .unwrap();

        assert!(!hwnd.0.is_null());
        assert!(IsWindow(hwnd).as_bool());

        // 關閉/銷毀視窗
        let _ = DestroyWindow(hwnd);
    }
}
