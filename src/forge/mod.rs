//! The forge behind a role: authentication now, pull request calls from #6.

#[cfg_attr(
    not(test),
    expect(dead_code, reason = "GitHub auth reads with this later in #5")
)]
mod answers;
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "GitHub auth signs with this later in #5")
)]
mod app_jwt;
#[expect(dead_code, reason = "GitHub auth calls this later in #5")]
mod http;

use std::fmt;

/// A bearer credential, held only in memory. `Debug` is redacted so it cannot reach
/// logs or messages.
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "constructed by GitHub auth later in #5")
)]
pub(crate) struct Token(String);

#[cfg_attr(
    not(test),
    expect(dead_code, reason = "called by GitHub auth later in #5")
)]
impl Token {
    pub(crate) fn new(token: String) -> Self {
        Self(token)
    }

    pub(crate) fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for Token {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("Token(<redacted>)")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn token_debug_is_redacted() {
        let token = Token::new("not-a-real-token".into());
        assert_eq!(format!("{token:?}"), "Token(<redacted>)");
    }
}
