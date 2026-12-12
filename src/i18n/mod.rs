use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Language {
    #[serde(rename = "zh-TW")]
    ZhTw,
    #[serde(rename = "en")]
    En,
}

impl Default for Language {
    fn default() -> Self {
        Self::detect()
    }
}

impl Language {
    pub fn from_str_opt(s: Option<&str>) -> Self {
        match s {
            Some("en") | Some("en-US") | Some("en-GB") => Language::En,
            Some("zh") | Some("zh-TW") | Some("zh-HK") | Some("zh-MO") | Some("zh-CN") => Language::ZhTw,
            _ => Self::detect(),
        }
    }

    pub fn code(&self) -> &'static str {
        match self {
            Language::ZhTw => "zh-TW",
            Language::En => "en",
        }
    }

    pub fn display_name(&self) -> &'static str {
        match self {
            Language::ZhTw => "繁體中文 (Traditional Chinese)",
            Language::En => "English",
        }
    }

    pub fn detect() -> Self {
        #[cfg(windows)]
        {
            extern "system" {
                fn GetUserDefaultUILanguage() -> u16;
            }
            let lang_id = unsafe { GetUserDefaultUILanguage() };
            let primary = lang_id & 0x03FF;
            if primary == 0x04 {
                Language::ZhTw
            } else {
                Language::En
            }
        }
        #[cfg(not(windows))]
        {
            Language::En
        }
    }

    // 系統匣選單文字
    pub fn tray_status_running(&self, app_name: &str, mount: &str, cap: &str) -> String {
        match self {
            Language::ZhTw => format!("{}: {} ({}) [服務常駐]", app_name, mount, cap),
            Language::En => format!("{}: {} ({}) [Service Running]", app_name, mount, cap),
        }
    }

    pub fn tray_status_stopped(&self, app_name: &str) -> String {
        match self {
            Language::ZhTw => format!("{}: 系統服務未啟動 / 離線", app_name),
            Language::En => format!("{}: Service Stopped / Offline", app_name),
        }
    }

    pub fn tray_toggle_stop(&self) -> &'static str {
        match self {
            Language::ZhTw => "⏹️ 停止系統服務 (Stop Service)",
            Language::En => "⏹️ Stop Service",
        }
    }

    pub fn tray_toggle_start(&self) -> &'static str {
        match self {
            Language::ZhTw => "▶️ 啟動系統服務 (Start Service)",
            Language::En => "▶️ Start Service",
        }
    }

    pub fn tray_service_restart(&self) -> &'static str {
        match self {
            Language::ZhTw => "🔄 重新啟動服務 (Restart Service)",
            Language::En => "🔄 Restart Service",
        }
    }

    pub fn tray_settings(&self) -> &'static str {
        match self {
            Language::ZhTw => "⚙️ 系統服務與磁碟設定 (Settings)...",
            Language::En => "⚙️ Settings...",
        }
    }

    pub fn tray_view_logs(&self) -> &'static str {
        match self {
            Language::ZhTw => "📋 查看運行日誌 (View Logs)...",
            Language::En => "📋 View Logs...",
        }
    }

    pub fn tray_snapshot(&self) -> &'static str {
        match self {
            Language::ZhTw => "💾 立即儲存快照 (Save Snapshot)",
            Language::En => "💾 Save Snapshot",
        }
    }

    pub fn tray_exit(&self) -> &'static str {
        match self {
            Language::ZhTw => "❌ 關閉監控面板 (Exit Tray - 磁碟保持常駐)",
            Language::En => "❌ Exit Monitor (Disk Stays Running)",
        }
    }

    pub fn tray_tooltip_running(&self, app_name: &str, mount: &str, cap: &str) -> String {
        match self {
            Language::ZhTw => format!("{} (服務常駐) - {} [{}]", app_name, mount, cap),
            Language::En => format!("{} (Service Running) - {} [{}]", app_name, mount, cap),
        }
    }

    pub fn tray_tooltip_stopped(&self, app_name: &str) -> String {
        match self {
            Language::ZhTw => format!("{} - 系統服務已停止", app_name),
            Language::En => format!("{} - Service Stopped", app_name),
        }
    }

    // Win32 設定視窗文字
    pub fn ui_window_title(&self) -> String {
        let ver = env!("RRD_APP_VERSION").trim().trim_start_matches('v');
        if ver.is_empty() {
            "Rust RAM Disk".to_string()
        } else {
            format!("Rust RAM Disk v{ver}")
        }
    }

    pub fn ui_gb_status(&self) -> &'static str {
        match self {
            Language::ZhTw => "目前磁碟狀態",
            Language::En => "Current Disk Status",
        }
    }

    pub fn ui_status_text(&self, mount: &str, size: &str, comp: &str) -> String {
        match self {
            Language::ZhTw => format!(
                "掛載代號：{}　｜　目前容量：{}　｜　壓縮：{}\n運行架構：Windows System Service (隨系統啟動，關閉 UI 磁碟不受影響)",
                mount, size, comp
            ),
            Language::En => format!(
                "Mount Drive: {} | Size: {} | Compression: {}\nArchitecture: Windows Service (Starts on boot; unaffected by closing UI)",
                mount, size, comp
            ),
        }
    }

    pub fn ui_gb_config(&self) -> &'static str {
        match self {
            Language::ZhTw => "虛擬磁碟參數配置",
            Language::En => "Virtual Disk Configuration",
        }
    }

    pub fn ui_lbl_drive(&self) -> &'static str {
        match self {
            Language::ZhTw => "磁碟代號 (Drive):",
            Language::En => "Drive Letter:",
        }
    }

    pub fn ui_lbl_size(&self) -> &'static str {
        match self {
            Language::ZhTw => "記憶體容量 (Size):",
            Language::En => "RAM Disk Size:",
        }
    }

    pub fn ui_lbl_compress(&self) -> &'static str {
        match self {
            Language::ZhTw => "壓縮模式 (Compress):",
            Language::En => "Compression:",
        }
    }

    pub fn ui_lbl_image(&self) -> &'static str {
        match self {
            Language::ZhTw => "快照映像檔路徑:",
            Language::En => "Snapshot Image Path:",
        }
    }

    pub fn ui_btn_browse(&self) -> &'static str {
        match self {
            Language::ZhTw => "瀏覽...",
            Language::En => "Browse...",
        }
    }

    pub fn ui_lbl_lang(&self) -> &'static str {
        match self {
            Language::ZhTw => "介面語言 (Language):",
            Language::En => "Language:",
        }
    }

    pub fn ui_lbl_autodirs(&self) -> &'static str {
        match self {
            Language::ZhTw => "自動建立目錄 (用分號或逗號區隔):",
            Language::En => "Auto Create Dirs (split by ';' or ','):",
        }
    }

    pub fn ui_chk_autostart(&self) -> &'static str {
        match self {
            Language::ZhTw => "隨 Windows 開機自動背景啟動 (服務設為 AutoStart + Systray 常駐)",
            Language::En => "Start automatically with Windows (AutoStart Service + Systray)",
        }
    }

    pub fn ui_lbl_note(&self) -> &'static str {
        match self {
            Language::ZhTw => "💡 提示：磁碟由系統服務全權代管，即使關閉本設定視窗或退出 Systray，磁碟機依然正常運作。",
            Language::En => "💡 Note: Disk is managed by system service; closing settings or tray keeps disk running.",
        }
    }

    pub fn ui_gb_service(&self) -> &'static str {
        match self {
            Language::ZhTw => "Windows 系統服務管理",
            Language::En => "Windows Service Management",
        }
    }

    pub fn ui_svc_running(&self) -> &'static str {
        match self {
            Language::ZhTw => "🟢 系統服務狀態：運行中 (Running) — 磁碟由服務全時維護，關閉 UI 磁碟不受影響",
            Language::En => "🟢 Service Status: Running — Maintained by background service",
        }
    }

    pub fn ui_svc_stopped(&self) -> &'static str {
        match self {
            Language::ZhTw => "🟡 系統服務狀態：已停止 (Stopped) — 點擊下方按鈕啟動服務以掛載磁碟",
            Language::En => "🟡 Service Status: Stopped — Click button below to start service",
        }
    }

    pub fn ui_svc_not_installed(&self) -> &'static str {
        match self {
            Language::ZhTw => "⚪ 系統服務狀態：尚未安裝 (Not Installed) — 點擊「註冊並啟動」可常駐於系統",
            Language::En => "⚪ Service Status: Not Installed — Click 'Install & Start' to register",
        }
    }

    pub fn ui_btn_svc_install(&self) -> &'static str {
        match self {
            Language::ZhTw => "🚀 註冊並啟動服務",
            Language::En => "🚀 Install & Start Service",
        }
    }

    pub fn ui_btn_svc_start(&self) -> &'static str {
        match self {
            Language::ZhTw => "▶️ 啟動服務",
            Language::En => "▶️ Start Service",
        }
    }

    pub fn ui_btn_svc_stop(&self) -> &'static str {
        match self {
            Language::ZhTw => "⏹️ 停止服務",
            Language::En => "⏹️ Stop Service",
        }
    }

    pub fn ui_btn_svc_uninstall(&self) -> &'static str {
        match self {
            Language::ZhTw => "🗑️ 卸載服務",
            Language::En => "🗑️ Uninstall Service",
        }
    }

    pub fn ui_lbl_svc_hint(&self) -> &'static str {
        match self {
            Language::ZhTw => "註冊為服務後，RAM Disk 將作為本機系統實體磁碟常駐，無需手動掛載。",
            Language::En => "When registered as service, RAM Disk persists as local system disk.",
        }
    }

    pub fn ui_btn_apply(&self) -> &'static str {
        match self {
            Language::ZhTw => "套用並儲存設定",
            Language::En => "Apply & Save Settings",
        }
    }

    pub fn ui_btn_cancel(&self) -> &'static str {
        match self {
            Language::ZhTw => "關閉",
            Language::En => "Close",
        }
    }

    pub fn ui_msg_applied(&self) -> &'static str {
        match self {
            Language::ZhTw => "設定已成功儲存並同步至系統服務！",
            Language::En => "Settings successfully applied and synchronized to system service!",
        }
    }
}
