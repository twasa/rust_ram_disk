fn main() {
    #[cfg(feature = "winfsp-mount")]
    winfsp::build::winfsp_link_delayload();

    #[cfg(windows)]
    {
        let mut res = winres::WindowsResource::new();
        res.set_icon("assets/icon.ico");
        res.compile().unwrap();
    }
}
