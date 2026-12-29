mod claude;
mod codex;
mod prompt;
mod turn;

use rolane::plan::session_link;

#[test]
fn a_session_link_ends_with_the_id() {
    let link = session_link("app://threads/", "01a2bf48-e306");
    assert_eq!(link.as_deref(), Ok("app://threads/01a2bf48-e306"));
}

#[test]
fn an_id_that_could_change_the_link_is_refused() {
    for id in ["", "a&calc", "a/../b", "a?x=1", "a b", "a%20b"] {
        assert!(session_link("app://threads/", id).is_err(), "{id}");
    }
}
