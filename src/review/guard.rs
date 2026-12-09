//! The rules a review must satisfy before it is posted (D8, D11). Pure: no I/O.

use crate::cli::ReviewEvent;

/// Fewest hex digits of a commit SHA accepted as an abbreviation.
const MIN_ABBREVIATION: usize = 7;

/// GitHub logins ignore case, and the GraphQL API names an app's bot `slug` where REST
/// says `slug[bot]`, so both spellings are one identity.
pub(crate) fn same_login(left: &str, right: &str) -> bool {
    let bare = |login: &str| {
        let login = login.trim();
        login
            .strip_suffix("[bot]")
            .unwrap_or(login)
            .to_ascii_lowercase()
    };
    let left = bare(left);
    !left.is_empty() && left == bare(right)
}

fn short(sha: &str) -> &str {
    sha.get(..MIN_ABBREVIATION).unwrap_or(sha)
}

/// Fails unless `given` is the pull request's head: the full SHA, or an abbreviation of
/// at least [`MIN_ABBREVIATION`] hex digits.
pub(crate) fn check_head(given: &str, actual: &str) -> Result<(), String> {
    let given = given.trim().to_ascii_lowercase();
    if given.len() < MIN_ABBREVIATION || !given.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err(format!(
            "--head must be a commit SHA of at least {MIN_ABBREVIATION} hex digits"
        ));
    }
    if actual.to_ascii_lowercase().starts_with(&given) {
        return Ok(());
    }
    Err(format!(
        "the pull request head moved: the review is for {}, the head is now {}; \
         review the new commits and submit again",
        short(&given),
        short(&actual.to_ascii_lowercase())
    ))
}

/// GitHub refuses to let anyone approve or block their own pull request (D11), so those
/// verdicts become a plain comment review. The notice says so.
pub(crate) fn effective_event(
    requested: ReviewEvent,
    pr_author: &str,
    actor: &str,
) -> (ReviewEvent, Option<String>) {
    if requested == ReviewEvent::Comment || !same_login(pr_author, actor) {
        return (requested, None);
    }
    let notice = format!(
        "this is {actor}'s own pull request, so {} is posted as a COMMENT review",
        super::event_name(requested)
    );
    (ReviewEvent::Comment, Some(notice))
}

#[cfg(test)]
mod tests {
    use super::*;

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

    #[test]
    fn own_pull_requests_cannot_be_approved_or_blocked() {
        for requested in [ReviewEvent::Approve, ReviewEvent::RequestChanges] {
            let (event, notice) = effective_event(requested, "Octocat", "octocat");
            assert_eq!(event, ReviewEvent::Comment);
            assert!(notice.unwrap().contains("own pull request"));
        }
        let (event, notice) = effective_event(ReviewEvent::Comment, "octocat", "octocat");
        assert_eq!((event, notice), (ReviewEvent::Comment, None));
    }

    #[test]
    fn other_authors_pull_requests_keep_the_requested_event() {
        let (event, notice) =
            effective_event(ReviewEvent::Approve, "hubot", "myname-reviewer[bot]");
        assert_eq!((event, notice), (ReviewEvent::Approve, None));
    }
}
