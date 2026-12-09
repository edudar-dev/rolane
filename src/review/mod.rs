//! Submitting a review (D8-D11): the logic against one small interface that the GitHub
//! backends implement, so the same rules apply whether rolane acts as the installed app
//! or, in an uninstalled repository, as the caller's own `gh` login (D11).

#![cfg_attr(
    not(test),
    expect(dead_code, reason = "consumed by the submit-review command, #7 Part B")
)]

mod guard;
mod input;

/// The name GitHub's REST API knows an event by.
fn event_name(event: crate::cli::ReviewEvent) -> &'static str {
    use crate::cli::ReviewEvent;
    match event {
        ReviewEvent::Approve => "APPROVE",
        ReviewEvent::RequestChanges => "REQUEST_CHANGES",
        ReviewEvent::Comment => "COMMENT",
    }
}
