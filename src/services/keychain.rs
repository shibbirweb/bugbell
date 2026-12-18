use crate::support::errors::AppError;

/// Holds the Sentry token: the system keychain in the app, a fake in tests.
pub trait SecretStore {
    fn get_token(&self) -> Result<Option<String>, AppError>;

    fn set_token(&self, token: &str) -> Result<(), AppError>;

    fn delete_token(&self) -> Result<(), AppError>;
}

/// The token in the system keychain (macOS Keychain, Windows Credential Manager, Linux Secret Service).
pub struct Keychain {
    service: String,
    account: String,
}

impl Keychain {
    /// The app's own entry: service `bugbell`, account `sentry-token`.
    pub fn new() -> Keychain {
        Keychain {
            service: "bugbell".to_string(),
            account: "sentry-token".to_string(),
        }
    }

    fn entry(&self) -> Result<keyring::Entry, AppError> {
        keyring::Entry::new(&self.service, &self.account).map_err(keychain_error)
    }
}

impl Default for Keychain {
    fn default() -> Keychain {
        Keychain::new()
    }
}

impl SecretStore for Keychain {
    fn get_token(&self) -> Result<Option<String>, AppError> {
        token_from_lookup(self.entry()?.get_password())
    }

    fn set_token(&self, token: &str) -> Result<(), AppError> {
        self.entry()?.set_password(token).map_err(keychain_error)
    }

    fn delete_token(&self) -> Result<(), AppError> {
        deletion_result(self.entry()?.delete_credential())
    }
}

/// A missing entry means no token was saved yet; that is not an error.
pub fn token_from_lookup(lookup: keyring::Result<String>) -> Result<Option<String>, AppError> {
    match lookup {
        Ok(token) => Ok(Some(token)),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(error) => Err(keychain_error(error)),
    }
}

/// Removing a token that is not there leaves the keychain as the user wanted it.
pub fn deletion_result(deletion: keyring::Result<()>) -> Result<(), AppError> {
    match deletion {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(error) => Err(keychain_error(error)),
    }
}

/// Two keyring errors carry the stored bytes; their message is fixed so the token never reaches the UI.
fn keychain_error(error: keyring::Error) -> AppError {
    let message = match error {
        keyring::Error::BadEncoding(_) => "the saved token is not valid text".to_string(),
        keyring::Error::BadDataFormat(_, _) => "the saved token is not in the expected format".to_string(),
        other => other.to_string(),
    };
    AppError::Keychain { message }
}
