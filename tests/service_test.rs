use rust_ram_disk::i18n::Language;
use rust_ram_disk::service::{self, parse_size_bytes, ServiceConfig, ServiceState};
use rust_ram_disk::tray::TrayManager;
use rust_ram_disk::ui::settings::SettingsConfig;

#[test]
fn test_parse_size_bytes() {
    assert_eq!(parse_size_bytes("512M").unwrap(), 512 * 1024 * 1024);
    assert_eq!(parse_size_bytes("1G").unwrap(), 1024 * 1024 * 1024);
    assert_eq!(parse_size_bytes("2g").unwrap(), 2 * 1024 * 1024 * 1024);
    assert_eq!(parse_size_bytes("4G").unwrap(), 4 * 1024 * 1024 * 1024);
    assert_eq!(parse_size_bytes("1024K").unwrap(), 1024 * 1024);
    assert_eq!(parse_size_bytes("4096").unwrap(), 4096);
    assert!(parse_size_bytes("").is_err());
    assert!(parse_size_bytes("invalid").is_err());
}

#[test]
fn test_service_config_serialization() {
    let cfg = ServiceConfig {
        mount_point: "S:".to_string(),
        size: "4G".to_string(),
        compress: "lz4".to_string(),
        image_path: Some("C:\\data\\ramdisk.img".to_string()),
        auto_start: true,
        language: Some("zh-TW".to_string()),
        auto_create_dirs: vec!["Temp".to_string(), "Cache".to_string()],
    };

    let json = serde_json::to_string_pretty(&cfg).unwrap();
    let loaded: ServiceConfig = serde_json::from_str(&json).unwrap();
    assert_eq!(cfg, loaded);

    // 測試向下相容：若舊版 config.json 無 auto_create_dirs 欄位，應反序列化為空清單
    let legacy_json = r#"{
        "mount_point": "R:",
        "size": "2G",
        "compress": "lz4",
        "image_path": null,
        "auto_start": true
    }"#;
    let legacy_loaded: ServiceConfig = serde_json::from_str(legacy_json).unwrap();
    assert_eq!(legacy_loaded.auto_create_dirs, Vec::<String>::new());
}

#[test]
fn test_service_config_to_settings_config_conversion() {
    let svc_cfg = ServiceConfig {
        mount_point: "R:".to_string(),
        size: "2G".to_string(),
        compress: "lz4".to_string(),
        image_path: None,
        auto_start: true,
        language: Some("en".to_string()),
        auto_create_dirs: vec!["Workspace".to_string()],
    };

    let settings_cfg: SettingsConfig = svc_cfg.clone().into();
    assert_eq!(settings_cfg.mount_point, "R:");
    assert_eq!(settings_cfg.size, "2G");
    assert_eq!(settings_cfg.compress, "lz4");
    assert_eq!(settings_cfg.image_path, None);
    assert!(settings_cfg.auto_start);
    assert_eq!(settings_cfg.language, Some("en".to_string()));
    assert_eq!(settings_cfg.auto_create_dirs, vec!["Workspace".to_string()]);

    let roundtrip: ServiceConfig = settings_cfg.into();
    assert_eq!(svc_cfg, roundtrip);
}

#[test]
fn test_auto_create_directories() {
    let temp_dir = std::env::temp_dir().join(format!(
        "rust_ram_disk_test_{}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let _ = std::fs::create_dir_all(&temp_dir);

    let dirs = vec![
        "Temp".to_string(),
        "Cache/Browser".to_string(),
        "  Logs  ".to_string(),
        "\\Downloads\\Sub".to_string(),
        "../illegal".to_string(), // should be skipped due to ..
        "".to_string(),          // empty, should be skipped
    ];

    let created = service::auto_create_directories(&temp_dir, &dirs);
    assert_eq!(created.len(), 4);
    assert!(temp_dir.join("Temp").is_dir());
    assert!(temp_dir.join("Cache").join("Browser").is_dir());
    assert!(temp_dir.join("Logs").is_dir());
    assert!(temp_dir.join("Downloads").join("Sub").is_dir());
    assert!(!temp_dir.join("illegal").exists());

    let _ = std::fs::remove_dir_all(&temp_dir);
}

#[test]
fn test_service_state_display() {
    assert_eq!(format!("{}", ServiceState::Running), "運行中 (Running)");
    assert_eq!(format!("{}", ServiceState::Stopped), "已停止 (Stopped)");
    assert_eq!(format!("{}", ServiceState::NotInstalled), "未安裝 (Not Installed)");
}

#[test]
fn test_i18n_language_strings() {
    let zh = Language::ZhTw;
    let en = Language::En;

    assert_eq!(zh.code(), "zh-TW");
    assert_eq!(en.code(), "en");

    assert!(zh.ui_window_title().starts_with("Rust RAM Disk v"));
    assert!(en.ui_window_title().starts_with("Rust RAM Disk v"));
    assert_eq!(zh.ui_window_title(), en.ui_window_title());

    assert!(zh.tray_toggle_stop().contains("停止系統服務"));
    assert!(en.tray_toggle_stop().contains("Stop Service"));

    assert_eq!(Language::from_str_opt(Some("en")), Language::En);
    assert_eq!(Language::from_str_opt(Some("zh-TW")), Language::ZhTw);
}

#[test]
fn test_service_query_status_smoke() {
    #[cfg(target_os = "windows")]
    {
        // 查詢本機 SCM 服務狀態，應回傳有效狀態而不崩潰
        let status = service::query_status();
        println!("Service query status result: {:?}", status);
        assert!(status.is_ok());
    }
}

#[test]
fn test_tray_manager_service_mode_creation() {
    #[cfg(target_os = "windows")]
    {
        let tray_res = TrayManager::new_service_mode("Rust RAM Disk", "R:", "2G", true, Language::ZhTw);
        assert!(tray_res.is_ok());
        let tray = tray_res.unwrap();
        assert!(tray.is_service_mode);
        assert!(tray.service_toggle_item.is_some());
        assert!(tray.service_restart_item.is_some());
        assert!(tray.unmount_item.is_none());
        assert_eq!(tray.language, Language::ZhTw);
    }
}

#[test]
fn test_tray_manager_standalone_mode_creation() {
    #[cfg(target_os = "windows")]
    {
        let tray_res = TrayManager::new_standalone_mode("Rust RAM Disk", "R:", "2G", Language::En);
        assert!(tray_res.is_ok());
        let tray = tray_res.unwrap();
        assert!(!tray.is_service_mode);
        assert!(tray.service_toggle_item.is_none());
        assert!(tray.unmount_item.is_some());
        assert_eq!(tray.language, Language::En);
    }
}
