use app::services::opener::{is_web_link, open_link_command};
use app::support::errors::AppError;

#[test]
fn web_links_open_with_the_system_opener() {
    let command_spec = open_link_command("https://acme.sentry.example/issues/123/").unwrap();

    if cfg!(target_os = "macos") {
        assert_eq!(command_spec.program, "open");
    }
    if cfg!(target_os = "windows") {
        assert_eq!(command_spec.program, "rundll32");
        assert_eq!(
            command_spec.args,
            ["url.dll,FileProtocolHandler", "https://acme.sentry.example/issues/123/"]
        );
        return;
    }
    assert_eq!(
        command_spec.args,
        vec!["https://acme.sentry.example/issues/123/".to_string()]
    );
}

#[test]
fn only_http_and_https_links_are_opened() {
    assert!(is_web_link("https://acme.sentry.example/issues/1/"));
    assert!(is_web_link("http://localhost:9000/issues/1/"));
    assert!(!is_web_link("file:///etc/passwd"));
    assert!(!is_web_link("-a Calculator"));
    assert!(!is_web_link("javascript:alert(1)"));
    assert!(!is_web_link("https://acme.sentry.example/a b"));
    assert!(!is_web_link("https://acme.sentry.example/\nx"));
    assert!(!is_web_link(""));
}

#[test]
fn other_links_are_refused_before_anything_starts() {
    assert_eq!(
        open_link_command("file:///etc/passwd"),
        Err(AppError::InvalidLink {
            link: "file:///etc/passwd".to_string(),
        })
    );
}
