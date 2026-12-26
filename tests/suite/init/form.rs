use rolane::init::form::form_page;

const SETTINGS: &str = "https://github.com/settings/apps";

#[test]
fn escaping_covers_the_characters_that_break_out_of_an_attribute() {
    let page = form_page(SETTINGS, r#"{"a":"<b>&'x'"}"#, "state");
    assert!(page.contains("{&quot;a&quot;:&quot;&lt;b&gt;&amp;&#39;x&#39;&quot;}"));
}

#[test]
fn the_manifest_cannot_close_its_attribute_or_add_markup() {
    let manifest = r#"{"name":"x\"><script>alert(1)</script>"}"#;
    let page = form_page(SETTINGS, manifest, "abc");
    assert!(!page.contains("<script>alert"), "{page}");
    assert!(page.contains("&lt;script&gt;alert(1)&lt;/script&gt;"));
    assert_eq!(
        page.matches("<script>").count(),
        1,
        "only the submit script"
    );
}

#[test]
fn the_form_posts_to_github_with_the_state_and_a_manifest_field() {
    let page = form_page(SETTINGS, "{}", "abc123");
    assert!(
        page.contains(
            r#"method="post" action="https://github.com/settings/apps/new?state=abc123""#
        )
    );
    assert!(page.contains(r#"<input type="hidden" name="manifest" value="{}">"#));
}

#[test]
fn a_state_with_markup_cannot_escape_the_action_attribute() {
    let page = form_page(SETTINGS, "{}", "\"><b>");
    assert!(!page.contains("<b>"), "{page}");
}
