use rolane::forge::Token;

#[test]
fn token_debug_is_redacted() {
    let token = Token::new("not-a-real-token".into());
    assert_eq!(format!("{token:?}"), "Token(<redacted>)");
}
