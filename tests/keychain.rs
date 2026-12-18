use app::services::keychain::{deletion_result, token_from_lookup};
use app::support::errors::AppError;

#[test]
fn a_saved_token_is_returned() {
    assert_eq!(
        token_from_lookup(Ok("test-token".to_string())),
        Ok(Some("test-token".to_string()))
    );
}

#[test]
fn no_entry_means_no_token_yet() {
    assert_eq!(token_from_lookup(Err(keyring::Error::NoEntry)), Ok(None));
}

#[test]
fn an_unreadable_token_is_an_error_that_never_shows_its_bytes() {
    let result = token_from_lookup(Err(keyring::Error::BadEncoding(b"test-token\xff".to_vec())));

    let Err(error) = result else {
        panic!("expected an error");
    };
    assert!(matches!(error, AppError::Keychain { .. }));
    assert!(!error.to_string().contains("test-token"));
    assert!(!format!("{error:?}").contains("116"));
}

#[test]
fn other_keychain_failures_are_reported() {
    let result = token_from_lookup(Err(keyring::Error::NoDefaultStore));

    let Err(AppError::Keychain { message }) = result else {
        panic!("expected a keychain error");
    };
    assert!(message.contains("No default store"));
}

#[test]
fn removing_a_token_that_is_not_there_is_fine() {
    assert_eq!(deletion_result(Ok(())), Ok(()));
    assert_eq!(deletion_result(Err(keyring::Error::NoEntry)), Ok(()));
    assert!(deletion_result(Err(keyring::Error::NoDefaultStore)).is_err());
}
