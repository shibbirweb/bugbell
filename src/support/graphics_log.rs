/// Prints what the graphics libraries report, for windows that stay empty. It is limited to them, because other libraries
/// could log the requests to Sentry with the token.
pub fn print_when_asked() {
    if std::env::var_os("BUGBELL_GRAPHICS_LOG").is_none() {
        return;
    }
    let mut logger = env_logger::Builder::new();
    for library in [
        "gpui",
        "gpui_platform_linux",
        "gpui_renderer_wgpu",
        "naga",
        "wgpu_core",
        "wgpu_hal",
    ] {
        logger.filter_module(library, log::LevelFilter::Info);
    }
    let _ = logger.try_init();
}
