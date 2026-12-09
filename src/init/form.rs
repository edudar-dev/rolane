//! The local page that hands the manifest to GitHub. A browser cannot be given a POST
//! directly, and GitHub takes the manifest only as a form field.

const NEW_APP_URL: &str = "https://github.com/settings/apps/new";

/// A page whose form posts `manifest` to GitHub on load, with `state` in the query.
pub(super) fn form_page(manifest: &str, state: &str) -> String {
    let action = html_escape(&format!("{NEW_APP_URL}?state={state}"));
    let manifest = html_escape(manifest);
    format!(
        "<!doctype html>\n<meta charset=\"utf-8\">\n\
         <meta name=\"referrer\" content=\"no-referrer\">\n\
         <title>rolane init</title>\n\
         <p>Sending the app manifest to GitHub. Nothing happens? Press the button.</p>\n\
         <form id=\"manifest-form\" method=\"post\" action=\"{action}\">\n\
         <input type=\"hidden\" name=\"manifest\" value=\"{manifest}\">\n\
         <button type=\"submit\">Continue to GitHub</button>\n\
         </form>\n\
         <script>document.getElementById(\"manifest-form\").submit();</script>\n"
    )
}

/// Escapes text for use inside a double-quoted HTML attribute.
fn html_escape(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for character in text.chars() {
        match character {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            '\'' => escaped.push_str("&#39;"),
            other => escaped.push(other),
        }
    }
    escaped
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escaping_covers_the_characters_that_break_out_of_an_attribute() {
        assert_eq!(
            html_escape(r#"{"a":"<b>&'x'"}"#),
            "{&quot;a&quot;:&quot;&lt;b&gt;&amp;&#39;x&#39;&quot;}"
        );
    }

    #[test]
    fn the_manifest_cannot_close_its_attribute_or_add_markup() {
        let manifest = r#"{"name":"x\"><script>alert(1)</script>"}"#;
        let page = form_page(manifest, "abc");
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
        let page = form_page("{}", "abc123");
        assert!(page.contains(
            r#"method="post" action="https://github.com/settings/apps/new?state=abc123""#
        ));
        assert!(page.contains(r#"<input type="hidden" name="manifest" value="{}">"#));
    }

    #[test]
    fn a_state_with_markup_cannot_escape_the_action_attribute() {
        let page = form_page("{}", "\"><b>");
        assert!(!page.contains("<b>"), "{page}");
    }
}
