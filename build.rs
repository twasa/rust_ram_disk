use std::process::Command;

fn resolve_app_version() -> String {
    if let Ok(ver) = std::env::var("RELEASE_VERSION") {
        let trimmed = ver.trim().trim_start_matches('v');
        if !trimmed.is_empty() {
            return trimmed.to_string();
        }
    }

    if let Ok(output) = Command::new("git")
        .args(["describe", "--tags", "--always", "--dirty"])
        .output()
    {
        if output.status.success() {
            let desc = String::from_utf8_lossy(&output.stdout).trim().to_string();
            let trimmed = desc.trim_start_matches('v');
            if !trimmed.is_empty() {
                return trimmed.to_string();
            }
        }
    }

    std::env::var("CARGO_PKG_VERSION").unwrap_or_else(|_| "0.0.0".to_string())
}

fn main() {
    println!("cargo:rerun-if-env-changed=RELEASE_VERSION");
    println!("cargo:rerun-if-changed=.git/HEAD");
    println!("cargo:rerun-if-changed=.git/refs/tags");

    let app_version = resolve_app_version();
    println!("cargo:rustc-env=RRD_APP_VERSION={app_version}");

    #[cfg(feature = "winfsp-mount")]
    winfsp::build::winfsp_link_delayload();

    #[cfg(windows)]
    {
        let mut res = winres::WindowsResource::new();
        res.set_icon("assets/icon.ico");
        if let Ok(ver) = std::env::var("RELEASE_VERSION") {
            let trimmed = ver.trim().trim_start_matches('v');
            if !trimmed.is_empty() {
                res.set("FileVersion", trimmed);
                res.set("ProductVersion", trimmed);
            }
        }
        res.compile().unwrap();
    }
}
