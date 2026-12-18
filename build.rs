fn main() {
    // macOS gets Slint's Cupertino style so the windows look native there; other systems keep Fluent.
    let style = match std::env::var("CARGO_CFG_TARGET_OS").as_deref() {
        Ok("macos") => "cupertino",
        _ => "fluent",
    };
    let config = slint_build::CompilerConfiguration::new().with_style(style.to_string());
    slint_build::compile_with_config("resources/ui/app.slint", config).expect("compile resources/ui/app.slint");
}
