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
    let configured_app = match app::app::configure() {
        Ok(configured_app) => configured_app,
        Err(error) => {
            eprintln!("bugbell: {error}");
            return ExitCode::FAILURE;
        }
    };
    match app::ui::run(configured_app) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("bugbell: {error}");
            ExitCode::FAILURE
        }
    }
}
