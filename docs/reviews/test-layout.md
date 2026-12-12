# Test layout audit

Audit of inline unit tests for issue #21. Classifications are in progress.

## `src/cli.rs`

- `cli_definition_is_consistent`: module interface.
- `help_flag_displays_help`: module interface.
- `role_help_displays_help`: module interface.
- `version_flag_displays_package_version`: module interface.
- `no_arguments_shows_help_instead_of_running`: module interface.
- `init_takes_a_role`: module interface.
- `status_accepts_json_and_repo`: module interface.
- `submit_review_parses_all_flags`: module interface.
- `submit_review_requires_head_and_event`: module interface.
- `submit_review_rejects_unknown_event`: module interface.
- `threads_and_reply_accept_json`: module interface.
- `co_author_takes_no_arguments`: module interface.
- `gh_passes_trailing_arguments_through_verbatim`: module interface.
- `gh_forwards_help_flags_to_the_provider_cli`: module interface.
- `gh_shim_forwards_help_flag_to_the_provider_cli`: module interface.
- `role_help_still_lists_gh`: module interface.
- `argv0_extracts_rolane_role`: module interface.
- `argv0_extracts_gh_role`: module interface.
- `argv0_ignores_directories`: module interface.
- `argv0_ignores_windows_exe_suffix_and_separators`: module interface.
- `argv0_keeps_dashes_inside_role_names`: module interface.
- `argv0_plain_rolane_has_no_role`: module interface.
- `argv0_without_role_name_has_no_role`: module interface.
- `rolane_shim_rewrites_to_as_role`: module interface.
- `gh_shim_sends_arguments_to_gh_passthrough`: module interface.
- `plain_invocation_is_not_rewritten`: module interface.

## `src/config.rs`

- `loads_a_role`: module interface.
- `save_then_load_keeps_new_and_existing_roles`: module interface.
- `missing_file_error_names_the_path`: module interface.
- `parse_error_names_the_path_and_line`: module interface.
- `unknown_role_error_lists_configured_roles`: module interface.
- `unsupported_provider_is_reported`: module interface.
- `incomplete_role_error_names_the_missing_field`: module interface.
- `co_author_trailer_is_exact`: module interface.
- `parses_https_and_ssh_origin_urls_on_github`: missing injectable origin seam.
- `records_the_other_known_providers`: missing injectable origin seam.
- `github_commands_refuse_other_providers_by_name`: missing injectable origin seam.
- `unknown_hosts_and_ssh_aliases_ask_for_repo`: missing injectable origin seam.
- `rejects_other_urls_without_echoing_them`: missing injectable origin seam.
- `repo_flag_overrides_origin_without_reading_it`: missing injectable origin seam.
- `repo_flag_must_be_owner_and_name`: missing injectable origin seam.
- `origin_lookup_failure_is_propagated`: missing injectable origin seam.

## `src/diff.rs`

- `parses_the_lines_each_file_kind_shows`: replace private parsed representation assertion with comment placement behaviour.
- `files_without_hunks_show_no_lines`: replace private parsed representation assertion with comment placement behaviour.
- `rejects_malformed_input_with_the_line_number`: replace private error field assertion with displayed error.
- `comments_are_inline_only_when_one_hunk_shows_the_whole_range`: module interface.
- `one_line_range_is_sent_as_a_single_line_comment`: module interface.
- `folded_comments_are_appended_to_the_body_with_citations`: module interface.
- `folding_into_an_empty_body_adds_no_leading_blank_lines`: module interface.
- `body_is_untouched_when_nothing_is_folded`: module interface.

## `src/forge/answers.rs`

- `found_installation_gives_its_id`: module interface.
- `contents_that_cannot_be_written_need_no_cap`: module interface.
- `writable_contents_are_lowered_to_read_and_the_rest_is_kept`: module interface.
- `unknown_permissions_are_an_error_not_read_only`: module interface.
- `an_ordinary_token_that_can_write_contents_is_refused`: module interface.
- `lookup_404_means_not_installed`: module interface.
- `any_other_lookup_answer_is_an_error`: module interface.
- `app_answer_naming_the_configured_app_confirms_it`: module interface.
- `any_other_app_answer_does_not_confirm_it`: module interface.
- `created_token_is_read`: module interface.
- `any_other_minting_answer_is_an_error`: module interface.
- `refusal_reports_the_status_and_githubs_message`: module interface.
- `unreadable_token_response_is_not_echoed`: module interface.

## `src/forge/app_jwt.rs`

- `jwt_is_rs256_with_a_backdated_iat_and_a_short_exp`: replace private claims type with test-owned deserialization.
- `a_key_that_is_not_rsa_pem_is_rejected_without_echoing_it`: module interface.
- `a_clock_before_1970_is_an_error`: module interface.

## `src/forge/gh_reviews.rs`

- `acts_as_the_login_gh_reports`: module interface.
- `a_gh_login_is_a_person_not_the_role`: module interface.
- `a_gh_login_resolves_threads_itself`: module interface.
- `a_failing_login_lookup_is_an_error`: module interface.
- `reads_the_pull_request_from_a_fixed_endpoint`: module interface.
- `reads_the_diff_with_the_diff_media_type`: module interface.
- `lists_threads_through_graphql_with_the_query_on_stdin`: module interface.
- `posts_the_review_as_json_on_stdin`: module interface.
- `resolves_a_thread_through_graphql`: module interface.
- `gh_failures_name_what_failed_and_what_gh_said`: module interface.

## `src/forge/github.rs`

- `installed_repository_gets_a_token_limited_to_it`: module interface with test double recording shared outside the private field.
- `writable_contents_still_give_a_token_that_only_reads_them`: module interface with test double recording shared outside the private field.
- `access_debug_shows_neither_the_token_nor_the_app_jwt`: module interface with test double recording shared outside the private field.
- `every_call_looks_up_the_installation_as_the_app`: module interface with test double recording shared outside the private field.
- `lookup_404_for_a_known_app_means_not_installed`: module interface with test double recording shared outside the private field.
- `lookup_404_for_an_unconfirmed_app_is_an_error`: module interface with test double recording shared outside the private field.
- `failed_lookup_is_an_error_and_mints_nothing`: module interface with test double recording shared outside the private field.
- `failed_minting_is_an_error_even_on_404`: module interface with test double recording shared outside the private field.
- `missing_or_invalid_key_is_an_error_naming_the_role`: module interface with test double recording shared outside the private field.
- `threads_are_collected_across_pages_as_the_given_token`: module interface with test double recording shared outside the private field.
- `repeated_cursor_stops_instead_of_looping`: module interface with test double recording shared outside the private field.
- `failed_listing_names_the_pull_request_and_never_the_token`: module interface with test double recording shared outside the private field.
- `reply_posts_the_body_to_the_thread`: module interface with test double recording shared outside the private field.
- `failed_reply_is_an_error`: module interface with test double recording shared outside the private field.

## `src/forge/http.rs`

- `request_carries_the_headers_github_requires`: missing seam to observe requests and client policy.
- `a_request_without_a_bearer_carries_no_authorization`: missing seam to observe requests and client policy.
- `diff_request_asks_for_the_diff_media_type`: missing seam to observe requests and client policy.
- `post_carries_its_json_body`: missing seam to observe requests and client policy.
- `a_path_cannot_change_the_host`: missing seam to observe requests and client policy.
- `authorization_is_hidden_from_debug_output`: missing seam to observe requests and client policy.
- `client_follows_no_redirect_and_leaves_statuses_to_the_caller`: missing seam to observe requests and client policy.

## `src/forge/installed.rs`

- `acts_as_the_apps_bot`: module interface with test double recording shared outside the private field.
- `reads_head_and_author_of_the_pull_request`: module interface with test double recording shared outside the private field.
- `reads_the_diff_with_the_diff_media_type`: module interface with test double recording shared outside the private field.
- `lists_threads_through_graphql_with_the_installation_token`: module interface with test double recording shared outside the private field.
- `posts_the_review_and_returns_its_url`: module interface with test double recording shared outside the private field.
- `a_refused_post_is_known_and_a_lost_answer_is_not`: module interface with test double recording shared outside the private field.
- `resolves_threads_with_one_token_minted_for_that_alone`: module interface with test double recording shared outside the private field.
- `reading_and_posting_never_use_the_write_token`: module interface with test double recording shared outside the private field.
- `a_failed_mint_is_not_retried_for_every_thread`: module interface with test double recording shared outside the private field.
- `resolves_threads_only_when_the_app_was_granted_it`: module interface with test double recording shared outside the private field.
- `without_the_permission_nothing_is_sent_to_resolve`: module interface with test double recording shared outside the private field.
- `failures_name_what_failed_and_never_the_token`: module interface with test double recording shared outside the private field.

## `src/forge/mod.rs`

- `token_debug_is_redacted`: module interface.

## `src/forge/registration.rs`

- `conversion_posts_the_code_and_keeps_only_id_slug_and_key`: module interface with test double recording shared outside the private field.
- `the_converted_app_prints_without_its_key`: module interface with test double recording shared outside the private field.
- `a_refused_or_unreadable_conversion_is_an_error_without_the_body`: module interface with test double recording shared outside the private field.
- `a_code_that_could_change_the_path_is_refused_before_any_request`: module interface with test double recording shared outside the private field.
- `the_bot_user_id_comes_from_the_escaped_bot_login`: module interface with test double recording shared outside the private field.
- `a_missing_bot_account_or_transport_failure_is_an_error`: module interface with test double recording shared outside the private field.

## `src/forge/review_wire.rs`

- `paths_name_the_repository_and_pull_request`: module interface.
- `pull_request_gives_head_and_author`: module interface.
- `unusable_pull_answers_are_errors`: module interface.
- `diff_is_the_body_of_a_200`: module interface.
- `review_request_carries_commit_event_body_and_comments`: module interface.
- `an_empty_approval_sends_neither_body_nor_comments`: module interface.
- `posted_review_gives_its_url`: module interface.
- `only_a_client_error_proves_the_review_was_not_posted`: module interface.

## `src/forge/threads.rs`

- `keeps_only_unresolved_threads_with_their_latest_comment`: module interface.
- `outdated_thread_has_no_current_line`: module interface.
- `deleted_author_is_none`: module interface.
- `thread_owner_is_the_first_comment_not_the_latest`: module interface.
- `deleted_opening_author_is_none`: module interface.
- `announced_next_page_gives_its_cursor`: module interface.
- `graphql_errors_fail_even_with_data`: module interface.
- `unusable_answers_are_errors_without_echoing_the_body`: module interface.
- `thread_without_comments_is_an_error`: module interface.
- `requests_carry_their_variables`: module interface.
- `reply_gives_the_new_comment`: module interface.
- `failed_reply_is_an_error`: module interface.
- `resolve_request_carries_the_thread`: module interface.
- `only_a_confirmed_resolution_succeeds`: module interface.

