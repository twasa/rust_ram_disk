use crate::i18n::Language;
use muda::{Menu, MenuItem, PredefinedMenuItem};
use thiserror::Error;
use tray_icon::{BadIcon, Icon, TrayIcon, TrayIconBuilder};

#[derive(Debug, Error)]
pub enum TrayError {
    #[error("建立系統匣圖示失敗: {0}")]
    IconError(#[from] tray_icon::Error),
    #[error("無效的圖示格式: {0}")]
    BadIcon(#[from] BadIcon),
    #[error("建立右鍵選單失敗: {0}")]
    MenuError(#[from] muda::Error),
}

pub struct TrayManager {
    _tray_icon: TrayIcon,
    _menu: Menu,
    pub language: Language,
    pub is_service_mode: bool,
    pub status_item: MenuItem,
    pub settings_item: MenuItem,
    pub view_logs_item: MenuItem,
    pub snapshot_item: MenuItem,
    pub service_toggle_item: Option<MenuItem>,
    pub service_restart_item: Option<MenuItem>,
    pub unmount_item: Option<MenuItem>,
    pub exit_item: MenuItem,
}

impl TrayManager {
    /// 建立系統服務監控模式的系統匣圖示
    pub fn new_service_mode(
        app_name: &str,
        mount_point: &str,
        capacity_str: &str,
        is_running: bool,
        language: Language,
    ) -> Result<Self, TrayError> {
        let menu = Menu::new();

        let status_text = if is_running {
            language.tray_status_running(app_name, mount_point, capacity_str)
        } else {
            language.tray_status_stopped(app_name)
        };
        let status_item = MenuItem::new(&status_text, false, None);

        let toggle_text = if is_running {
            language.tray_toggle_stop()
        } else {
            language.tray_toggle_start()
        };
        let service_toggle_item = MenuItem::new(toggle_text, true, None);
        let service_restart_item = MenuItem::new(language.tray_service_restart(), true, None);

        let settings_item = MenuItem::new(language.tray_settings(), true, None);
        let view_logs_item = MenuItem::new(language.tray_view_logs(), true, None);
        let separator1 = PredefinedMenuItem::separator();
        let snapshot_item = MenuItem::new(language.tray_snapshot(), true, None);
        let separator2 = PredefinedMenuItem::separator();
        let exit_item = MenuItem::new(language.tray_exit(), true, None);

        menu.append(&status_item)?;
        menu.append(&settings_item)?;
        menu.append(&view_logs_item)?;
        menu.append(&separator1)?;
        menu.append(&service_toggle_item)?;
        menu.append(&service_restart_item)?;
        menu.append(&snapshot_item)?;
        menu.append(&separator2)?;
        menu.append(&exit_item)?;

        // 依據服務狀態生成代表圖示 (運行中優先採用內嵌之專屬自訂圖示，停止/離線時採用橘黃色警示指示)
        let icon = Self::get_service_icon(is_running)?;

        let tooltip = if is_running {
            language.tray_tooltip_running(app_name, mount_point, capacity_str)
        } else {
            language.tray_tooltip_stopped(app_name)
        };

        let tray_icon = TrayIconBuilder::new()
            .with_menu(Box::new(menu.clone()))
            .with_tooltip(tooltip)
            .with_icon(icon)
            .build()?;

        Ok(Self {
            _tray_icon: tray_icon,
            _menu: menu,
            language,
            is_service_mode: true,
            status_item,
            settings_item,
            view_logs_item,
            snapshot_item,
            service_toggle_item: Some(service_toggle_item),
            service_restart_item: Some(service_restart_item),
            unmount_item: None,
            exit_item,
        })
    }

    /// 建立獨立本機掛載模式的系統匣圖示 (相容獨立掛載指令)
    pub fn new_standalone_mode(
        app_name: &str,
        mount_point: &str,
        capacity_str: &str,
        language: Language,
    ) -> Result<Self, TrayError> {
        let menu = Menu::new();

        let status_text = format!("{}: {} ({}) [本機掛載]", app_name, mount_point, capacity_str);
        let status_item = MenuItem::new(&status_text, false, None);
        let settings_item = MenuItem::new(language.tray_settings(), true, None);
        let view_logs_item = MenuItem::new(language.tray_view_logs(), true, None);
        let separator1 = PredefinedMenuItem::separator();
        let snapshot_item = MenuItem::new(language.tray_snapshot(), true, None);
        let unmount_item = MenuItem::new("⏏️ 卸載磁碟 (Unmount)", true, None);
        let separator2 = PredefinedMenuItem::separator();
        let exit_item = MenuItem::new(language.tray_exit(), true, None);

        menu.append(&status_item)?;
        menu.append(&settings_item)?;
        menu.append(&view_logs_item)?;
        menu.append(&separator1)?;
        menu.append(&snapshot_item)?;
        menu.append(&unmount_item)?;
        menu.append(&separator2)?;
        menu.append(&exit_item)?;

        let icon = Self::get_service_icon(true)?;

        let tray_icon = TrayIconBuilder::new()
            .with_menu(Box::new(menu.clone()))
            .with_tooltip(format!("{} - {}", app_name, mount_point))
            .with_icon(icon)
            .build()?;

        Ok(Self {
            _tray_icon: tray_icon,
            _menu: menu,
            language,
            is_service_mode: false,
            status_item,
            settings_item,
            view_logs_item,
            snapshot_item,
            service_toggle_item: None,
            service_restart_item: None,
            unmount_item: Some(unmount_item),
            exit_item,
        })
    }

    pub fn tray_icon(&self) -> &TrayIcon {
        &self._tray_icon
    }

    /// 動態更新服務運行狀態文字與圖示
    pub fn update_service_status(&self, mount_point: &str, capacity_str: &str, is_running: bool) {
        if is_running {
            self.status_item.set_text(self.language.tray_status_running("Rust RAM Disk", mount_point, capacity_str));
            if let Some(ref toggle) = self.service_toggle_item {
                toggle.set_text(self.language.tray_toggle_stop());
            }
            let _ = self._tray_icon.set_tooltip(Some(self.language.tray_tooltip_running("Rust RAM Disk", mount_point, capacity_str)));
            if let Ok(icon) = Self::get_service_icon(true) {
                let _ = self._tray_icon.set_icon(Some(icon));
            }
        } else {
            self.status_item.set_text(self.language.tray_status_stopped("Rust RAM Disk"));
            if let Some(ref toggle) = self.service_toggle_item {
                toggle.set_text(self.language.tray_toggle_start());
            }
            let _ = self._tray_icon.set_tooltip(Some(self.language.tray_tooltip_stopped("Rust RAM Disk")));
            if let Ok(icon) = Self::get_service_icon(false) {
                let _ = self._tray_icon.set_icon(Some(icon));
            }
        }
    }

    /// 動態更新選單狀態列文字
    pub fn update_status(&self, text: &str) {
        self.status_item.set_text(text);
    }

    /// 獲取系統匣代表圖示 (優先載入二進位檔內建之專屬自訂圖示資源，若未編譯資源或平台不支援時提供備援狀態指示)
    pub fn get_service_icon(is_running: bool) -> Result<Icon, TrayError> {
        #[cfg(windows)]
        {
            if let Ok(icon) = Icon::from_resource(1, None) {
                return Ok(icon);
            }
        }
        let icon_rgba = if is_running {
            Self::generate_service_running_icon_rgba(16, 16)
        } else {
            Self::generate_service_stopped_icon_rgba(16, 16)
        };
        Ok(Icon::from_rgba(icon_rgba, 16, 16)?)
    }

    /// 生成服務正常運行之青藍色圖示
    fn generate_service_running_icon_rgba(width: u32, height: u32) -> Vec<u8> {
        let mut rgba = Vec::with_capacity((width * height * 4) as usize);
        for y in 0..height {
            for x in 0..width {
                let is_border = x == 0 || x == width - 1 || y == 0 || y == height - 1;
                if is_border {
                    rgba.extend_from_slice(&[0, 80, 160, 255]);
                } else if (x + y) % 3 == 0 {
                    rgba.extend_from_slice(&[0, 220, 255, 255]); // bright cyan
                } else {
                    rgba.extend_from_slice(&[0, 150, 220, 255]);
                }
            }
        }
        rgba
    }

    /// 生成服務停止/離線時之橘黃色警示圖示
    fn generate_service_stopped_icon_rgba(width: u32, height: u32) -> Vec<u8> {
        let mut rgba = Vec::with_capacity((width * height * 4) as usize);
        for y in 0..height {
            for x in 0..width {
                let is_border = x == 0 || x == width - 1 || y == 0 || y == height - 1;
                if is_border {
                    rgba.extend_from_slice(&[180, 100, 0, 255]);
                } else if (x + y) % 3 == 0 {
                    rgba.extend_from_slice(&[255, 180, 50, 255]); // bright orange/yellow
                } else {
                    rgba.extend_from_slice(&[220, 140, 20, 255]);
                }
            }
        }
        rgba
    }
}
