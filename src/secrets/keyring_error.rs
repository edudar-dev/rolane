//! Redact and describe keyring failures.

use super::missing_key;

/// Describe a keyring error without exposing secret bytes.
pub(crate) fn describe(
    role: &str,
    error: &keyring::Error,
    store_status: &keyring::Result<()>,
) -> String {
    // keyring reports only that there is no store; why is in its status. The cause is
    // described like any other error, so secret bytes stay unformatted.
    if let keyring::Error::NoDefaultStore = error
        && let Err(cause) = store_status
    {
        return describe(role, cause, &Ok(()));
    }
    match error {
        keyring::Error::NoEntry => missing_key(role),
        // These variants carry the secret bytes, so nothing from them is formatted.
        keyring::Error::BadEncoding(_) | keyring::Error::BadDataFormat(..) => {
            format!("the OS keyring entry for role `{role}` is unreadable")
        }
        other => format!("OS keyring error for role `{role}`: {other}"),
    }
}
