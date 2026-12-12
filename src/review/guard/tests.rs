use super::guard::{check_head, same_login};

#[test]
fn logins_match_ignoring_case_and_the_bot_suffix() {
    assert!(same_login("myname-reviewer[bot]", "myname-reviewer"));
    assert!(same_login("MyName-Reviewer", "myname-reviewer[bot]"));
    assert!(same_login("octocat", "octocat"));
    assert!(!same_login("octocat", "octocat2"));
    assert!(!same_login("", ""));
}

const HEAD: &str = "0123456789abcdef0123456789abcdef01234567";

#[test]
fn head_matches_in_full_or_by_abbreviation() {
    for given in [
        HEAD,
        "0123456",
        "0123456789ab",
        &HEAD.to_uppercase(),
        " 0123456 ",
    ] {
        assert_eq!(check_head(given, HEAD), Ok(()), "{given:?}");
    }
}

#[test]
fn moved_head_names_both_short_shas() {
    let other = "fedcba9876543210fedcba9876543210fedcba98";
    let error = check_head(other, HEAD).unwrap_err();
    assert!(
        error.contains("fedcba9") && error.contains("0123456"),
        "{error}"
    );
    assert!(error.contains("moved"), "{error}");
}

#[test]
fn unusable_heads_are_errors() {
    for given in [
        "",
        "012345",
        "0123456z",
        "main",
        "0123456789abcdef0123456789abcdef012345678",
    ] {
        assert!(check_head(given, HEAD).is_err(), "{given:?}");
    }
}
