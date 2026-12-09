//! Submitting a review (D8-D11): the logic against one small interface that the GitHub
//! backends implement, so the same rules apply whether rolane acts as the installed app
//! or, in an uninstalled repository, as the caller's own `gh` login (D11).

#![cfg_attr(
    not(test),
    expect(dead_code, reason = "consumed by the submit-review command, #7 Part B")
)]

mod input;
