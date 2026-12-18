use crate::support::errors::AppError;

/// Holds the Sentry token: the system keychain in the app, a fake in tests.
pub trait SecretStore {
    fn get_token(&self) -> Result<Option<String>, AppError>;

    fn set_token(&self, token: &str) -> Result<(), AppError>;

    fn delete_token(&self) -> Result<(), AppError>;
}
