// A tray app has no console window on Windows. `bugbell mcp` still talks over the pipes its client gives it.
#![cfg_attr(windows, windows_subsystem = "windows")]

use std::process::ExitCode;

fn main() -> ExitCode {
    match std::env::args().nth(1).as_deref() {
        None => run_tray_app(),
        Some("mcp") => app::console::mcp::run(),
        Some(command) => {
            eprintln!("bugbell: unknown command `{command}`");
            ExitCode::from(2)
        }
    }
}

fn run_tray_app() -> ExitCode {
    #[cfg(target_os = "linux")]
    {
        app::support::graphics_log::print_when_asked();
        app::services::graphics::avoid_software_vulkan();
    }
    let mut running_instance = None;
    // macOS itself brings up the app that runs.
    if !cfg!(target_os = "macos") {
        match app::app::claim_running_instance() {
            Ok(Some(claimed_instance)) => running_instance = Some(claimed_instance),
            Ok(None) => return ExitCode::SUCCESS,
            Err(error) => eprintln!("bugbell: cannot tell whether Bugbell runs already: {error}"),
        }
    }
    let configured_app = match app::app::configure() {
        Ok(configured_app) => configured_app,
        Err(error) => {
            eprintln!("bugbell: {error}");
            return ExitCode::FAILURE;
        }
    };
    app::ui::run(configured_app, running_instance);
    ExitCode::SUCCESS
}
