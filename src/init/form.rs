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
