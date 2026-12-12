# Test layout audit

Audit of the original inline unit tests for issue #21. Each entry records whether the
original test used the module interface, a private item, or a missing seam. The migration
uses sibling tests and, for externally visible CLI help, integration tests.

The socket-based initialization fixture is replaced by an in-memory callback. Callback
request and deadline tests use scripted connections and a controlled clock; endpoint tests
check the bind address and generated URLs. A real-repository CLI dry run verifies the forge
path. A temporary smoke harness also exercises the current callback server with real
loopback HTTP requests; the harness is not committed.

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
- `save_then_load_keeps_new_and_existing_roles`: replace the private role table assertion
  with role names and the persisted unknown field.
- `missing_file_error_names_the_path`: module interface.
- `parse_error_names_the_path_and_line`: module interface.
- `unknown_role_error_lists_configured_roles`: module interface.
- `unsupported_provider_is_reported`: module interface.
- `incomplete_role_error_names_the_missing_field`: module interface.
- `co_author_trailer_is_exact`: module interface.
- `parses_https_and_ssh_origin_urls_on_github`: missing injectable origin seam.
- `records_the_other_known_providers`: use the injectable origin seam and assert the named
  provider error; the private repository field for non-GitHub hosts is not observable.
- `github_commands_refuse_other_providers_by_name`: missing injectable origin seam.
- `unknown_hosts_and_ssh_aliases_ask_for_repo`: missing injectable origin seam.
- `rejects_other_urls_without_echoing_them`: missing injectable origin seam.
- `repo_flag_overrides_origin_without_reading_it`: missing injectable origin seam.
- `repo_flag_must_be_owner_and_name`: missing injectable origin seam.
- `origin_lookup_failure_is_propagated`: missing injectable origin seam.

## `src/diff.rs`

- `parses_the_lines_each_file_kind_shows`: replace private parsed representation assertion
  with comment placement behaviour.
- `files_without_hunks_show_no_lines`: replace private parsed representation assertion with
  comment placement behaviour.
- `rejects_malformed_input_with_the_line_number`: replace private error field assertion with
  displayed error.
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

- `jwt_is_rs256_with_a_backdated_iat_and_a_short_exp`: replace private claims type with
  test-owned deserialization.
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

- `installed_repository_gets_a_token_limited_to_it`: module interface with test double
  recording shared outside the private field.
- `writable_contents_still_give_a_token_that_only_reads_them`: module interface with test
  double recording shared outside the private field.
- `access_debug_shows_neither_the_token_nor_the_app_jwt`: module interface with test double
  recording shared outside the private field.
- `every_call_looks_up_the_installation_as_the_app`: module interface with test double
  recording shared outside the private field.
- `lookup_404_for_a_known_app_means_not_installed`: module interface with test double
  recording shared outside the private field.
- `lookup_404_for_an_unconfirmed_app_is_an_error`: module interface with test double recording
  shared outside the private field.
- `failed_lookup_is_an_error_and_mints_nothing`: module interface with test double recording
  shared outside the private field.
- `failed_minting_is_an_error_even_on_404`: module interface with test double recording shared
  outside the private field.
- `missing_or_invalid_key_is_an_error_naming_the_role`: module interface with test double
  recording shared outside the private field.
- `threads_are_collected_across_pages_as_the_given_token`: module interface with test double
  recording shared outside the private field.
- `repeated_cursor_stops_instead_of_looping`: module interface with test double recording
  shared outside the private field.
- `failed_listing_names_the_pull_request_and_never_the_token`: module interface with test
  double recording shared outside the private field.
- `reply_posts_the_body_to_the_thread`: module interface with test double recording shared
  outside the private field.
- `failed_reply_is_an_error`: module interface with test double recording shared outside the
  private field.

## `src/forge/http.rs`

- `request_carries_the_headers_github_requires`: missing seam to observe requests and client
  policy.
- `a_request_without_a_bearer_carries_no_authorization`: missing seam to observe requests and
  client policy.
- `diff_request_asks_for_the_diff_media_type`: missing seam to observe requests and client
  policy.
- `post_carries_its_json_body`: missing seam to observe requests and client policy.
- `a_path_cannot_change_the_host`: missing seam to observe requests and client policy.
- `authorization_is_hidden_from_debug_output`: missing seam to observe requests and client
  policy.
- `client_follows_no_redirect_and_leaves_statuses_to_the_caller`: missing seam to observe
  requests and client policy.

## `src/forge/installed.rs`

- `acts_as_the_apps_bot`: module interface with test double recording shared outside the
  private field.
- `reads_head_and_author_of_the_pull_request`: module interface with test double recording
  shared outside the private field.
- `reads_the_diff_with_the_diff_media_type`: module interface with test double recording
  shared outside the private field.
- `lists_threads_through_graphql_with_the_installation_token`: module interface with test
  double recording shared outside the private field.
- `posts_the_review_and_returns_its_url`: module interface with test double recording shared
  outside the private field.
- `a_refused_post_is_known_and_a_lost_answer_is_not`: module interface with test double
  recording shared outside the private field.
- `resolves_threads_with_one_token_minted_for_that_alone`: module interface with test double
  recording shared outside the private field.
- `reading_and_posting_never_use_the_write_token`: module interface with test double recording
  shared outside the private field.
- `a_failed_mint_is_not_retried_for_every_thread`: module interface with test double recording
  shared outside the private field.
- `resolves_threads_only_when_the_app_was_granted_it`: module interface with test double
  recording shared outside the private field.
- `without_the_permission_nothing_is_sent_to_resolve`: module interface with test double
  recording shared outside the private field.
- `failures_name_what_failed_and_never_the_token`: module interface with test double recording
  shared outside the private field.

## `src/forge/mod.rs`

- `token_debug_is_redacted`: module interface.

## `src/forge/registration.rs`

- `conversion_posts_the_code_and_keeps_only_id_slug_and_key`: module interface with test
  double recording shared outside the private field.
- `the_converted_app_prints_without_its_key`: module interface with test double recording
  shared outside the private field.
- `a_refused_or_unreadable_conversion_is_an_error_without_the_body`: module interface with
  test double recording shared outside the private field.
- `a_code_that_could_change_the_path_is_refused_before_any_request`: module interface with
  test double recording shared outside the private field.
- `the_bot_user_id_comes_from_the_escaped_bot_login`: module interface with test double
  recording shared outside the private field.
- `a_missing_bot_account_or_transport_failure_is_an_error`: module interface with test double
  recording shared outside the private field.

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

## `src/gh.rs`

- `runs_gh_with_the_arguments_unchanged`: module interface.
- `installed_role_gets_its_token_in_the_child_environment_only`: module interface.
- `installed_role_clears_other_credentials_gh_would_use`: module interface.
- `uninstalled_role_changes_only_the_repository`: module interface.
- `both_accesses_pin_the_repository_over_an_inherited_one`: module interface.
- `repository_flags_are_refused_before_a_double_dash`: module interface.
- `listed_commands_are_allowed`: replace private argument check with check_args.
- `unlisted_commands_are_refused_with_the_allowed_list`: replace the private check with
  `check_args`; the `-R` case is covered by the repository flag test.
- `api_may_not_leave_github_or_replace_the_authorization`: replace private argument check with
  check_args.
- `clustered_short_flags_cannot_hide_the_repository_or_header_flags`: replace private argument
  check with check_args.
- `other_short_flags_and_values_after_a_double_dash_are_allowed`: replace private argument
  check with check_args.
- `only_the_pinned_repository_may_be_named_by_url`: module interface.
- `header_names_are_found_in_every_form`: replace private argument check with check_args.
- `repo_view_names_no_repository_or_only_the_pinned_one`: module interface.
- `urls_inside_flag_values_are_checked`: module interface.
- `flags_that_name_a_repository_are_refused_in_every_form`: test the documented flag directly;
  drop the private-list membership assertion because it repeats that test input.
- `urls_without_slashes_and_comma_lists_are_checked_in_every_position`: module interface.
- `quoted_list_parts_are_checked_like_bare_ones`: module interface.
- `subcommands_that_name_a_destination_repository_are_refused`: replace private argument check
  with check_args.
- `other_arguments_are_allowed`: module interface.
- `fallback_notice_names_role_and_repository`: module interface.
- `exit_status_passes_gh_codes_through`: missing process execution seam.
- `api_calls_run_gh_api_as_the_caller_on_the_pinned_host`: missing process execution seam.
- `what_gh_said_is_shortened_to_one_line`: missing process execution seam.

## `src/init/browser.rs`

- `the_opener_gets_the_url_as_one_argument`: missing injectable opener seam.
- `ordinary_urls_are_plain`: replace private validation call with browser behaviour.
- `urls_with_shell_syntax_or_other_schemes_are_not_plain`: replace private validation call
  with browser behaviour.
- `an_unplain_url_is_refused_before_anything_starts`: module interface.
- `a_slow_opener_does_not_block_the_caller`: replaced by `reaps_without_waiting_on_the_caller`,
  which uses a controlled child instead of a timer and a sleeping process.
- `an_opener_that_cannot_start_is_an_error`: missing injectable opener seam.

## `src/init/callback.rs`

- `states_are_long_hex_and_differ_between_runs`: replace private length constant with the
  documented state contract.
- `callback_with_the_right_state_yields_the_code`: module interface.
- `callback_ignores_extra_params_and_their_order`: module interface.
- `callback_with_another_state_is_rejected`: module interface.
- `callback_without_state_or_code_is_rejected`: module interface.
- `github_error_with_the_right_state_fails_the_flow`: module interface.
- `github_error_with_another_state_cannot_fail_the_flow`: module interface.
- `other_paths_are_unrelated`: module interface.
- `percent_escapes_in_the_state_are_decoded_before_comparing`: module interface.
- `percent_decoding_keeps_invalid_escapes`: replace private decoder call through callback
  classification.

## `src/init/create.rs`

These tests used the module interface but required a callback factory seam to avoid sockets.

- `creates_the_role_stores_the_key_and_keeps_other_roles`: module interface.
- `a_role_without_a_preset_fails_before_anything_happens`: module interface.
- `a_configured_role_is_refused_before_the_browser_opens`: module interface.
- `a_stored_key_is_refused_and_left_alone`: module interface.
- `no_confirmation_in_time_creates_nothing`: module interface.
- `a_key_that_cannot_be_stored_is_reported_with_the_app_to_delete`: module interface.
- `a_failed_bot_lookup_keeps_the_key_and_says_how_to_finish`: module interface.
- `a_failed_config_write_keeps_the_key_and_prints_the_role_to_add`: module interface.
- `a_role_added_while_waiting_is_not_overwritten`: module interface.
- `both_addresses_are_printed_even_when_the_opener_starts`: module interface.
- `an_unopenable_install_page_is_a_notice_with_the_address`: module interface.

## `src/init/form.rs`

- `escaping_covers_the_characters_that_break_out_of_an_attribute`: replace private escape call
  through the form page.
- `the_manifest_cannot_close_its_attribute_or_add_markup`: module interface.
- `the_form_posts_to_github_with_the_state_and_a_manifest_field`: module interface.
- `a_state_with_markup_cannot_escape_the_action_attribute`: module interface.

## `src/init/loopback.rs`

- `serves_the_form_page_then_returns_the_code_of_the_redirect`: replaced by
  `serves_the_form_to_the_bound_host` and `accepted_callback_returns_its_code` through
  the request boundary.
- `unrelated_and_forged_requests_do_not_end_the_wait`: replaced by
  `unrelated_and_forged_requests_are_rejected_without_ending_the_flow`.
- `a_post_is_refused_and_ignored`: replaced by `post_is_refused_without_ending_the_flow`.
- `an_error_from_github_with_the_right_state_ends_the_wait_with_it`: replaced by
  `github_error_for_the_expected_state_ends_the_flow`.
- `nothing_arriving_in_time_is_an_error`: replaced by
  `no_callback_before_the_deadline_is_an_error` with a controlled clock.
- `listens_on_the_loopback_interface_only`: replaced by
  `binds_only_to_an_ephemeral_loopback_address` and
  `addresses_name_the_bound_port_and_callback_path`. These check the requested address and
  URL construction; the actual OS bind is a product check.
- `a_missing_or_foreign_host_gets_400_and_the_wait_goes_on`: replaced by
  `missing_foreign_or_duplicate_host_does_not_reveal_the_form`.
- `the_host_header_name_is_case_insensitive`: replaced by
  `host_header_name_is_case_insensitive`.
- `a_client_that_drips_its_request_is_cut_off_at_the_head_deadline`: replaced by
  `slow_head_is_cut_off_and_the_next_callback_can_succeed` with a scripted client.
- `a_slow_client_cannot_hold_the_wait_past_the_flow_deadline`: replaced by
  `slow_client_cannot_outlast_the_flow_deadline` with a controlled clock.

## `src/init/role_config.rs`

- `a_missing_config_file_is_an_empty_config`: module interface.
- `an_unreadable_config_file_is_an_error_not_an_empty_config`: module interface.
- `a_configured_role_is_refused_even_when_this_version_cannot_read_it`: module interface.
- `a_stored_key_is_refused`: module interface.
- `writing_a_role_keeps_the_others`: module interface.
- `writing_a_role_that_appeared_meanwhile_is_refused_and_leaves_it`: module interface.
- `writing_creates_the_directory_of_a_first_config`: module interface.

## `src/init.rs`

- `reviewer_manifest_has_the_permissions_of_d5`: module interface.
- `implementer_manifest_has_the_permissions_of_d5`: module interface.
- `manifest_is_private_named_for_the_role_and_redirects_to_the_loopback`: module interface.
- `manifest_subscribes_to_no_events_and_sets_no_webhook`: module interface.
- `presets_exist_for_reviewer_and_implementer_only`: module interface.

## `src/input.rs`

- `reads_everything_and_drops_trailing_whitespace`: module interface.
- `keeps_leading_indentation`: module interface.
- `empty_or_blank_input_is_an_error`: module interface.
- `invalid_utf8_is_an_error`: module interface.
- `read_failure_is_an_error`: module interface.

## `src/output.rs`

- `plain_text_has_one_labeled_line_per_fact`: module interface.
- `plain_text_marks_errors_and_skips`: module interface.
- `json_carries_the_same_facts`: module interface.
- `only_an_error_check_makes_the_report_fail`: module interface.
- `threads_text_has_labeled_blocks_starting_with_the_id`: module interface.
- `locations_never_invent_a_line`: module interface.
- `no_threads_says_so`: module interface.
- `threads_json_carries_the_same_facts`: module interface.
- `init_output_names_the_role_and_where_the_key_is_but_holds_no_key`: module interface.
- `reply_output_names_thread_and_comment`: module interface.
- `posted_review_text_gives_the_url_and_the_counts`: module interface.
- `a_downgrade_is_visible_in_text_and_json`: module interface.
- `posted_review_json_carries_the_same_facts`: module interface.
- `dry_run_text_shows_everything_that_would_be_posted`: module interface.
- `threads_left_to_the_maintainer_are_labeled_in_text`: module interface.
- `threads_left_to_the_maintainer_are_a_json_field`: module interface.
- `dry_run_json_carries_the_review_content`: module interface.

## `src/review/guard.rs`

- `logins_match_ignoring_case_and_the_bot_suffix`: module interface.
- `head_matches_in_full_or_by_abbreviation`: module interface.
- `moved_head_names_both_short_shas`: module interface.
- `unusable_heads_are_errors`: module interface.
- `own_unresolved_threads_block_approval_and_are_listed`: module interface.
- `approval_passes_when_own_threads_are_being_resolved_or_allowed`: module interface.
- `threads_of_other_authors_never_block`: module interface.
- `only_current_unresolved_threads_can_be_resolved`: module interface.
- `own_pull_requests_cannot_be_approved_or_blocked`: module interface.
- `other_authors_pull_requests_keep_the_requested_event`: module interface.
- `composing_counts_inline_and_folded_comments`: module interface.
- `only_approval_may_be_empty`: module interface.
- `inline_comments_or_folded_text_make_an_empty_body_acceptable`: module interface.

## `src/review/handover.rs`

- `the_note_lists_only_the_named_threads_in_the_given_order`: module interface.

## `src/review/input.rs`

- `body_alone_is_a_review`: module interface.
- `full_review_keeps_every_field`: module interface.
- `invalid_input_names_the_field`: module interface.

## `src/review/submit.rs`

- `a_persons_login_never_gives_a_verdict`: module interface.
- `the_notice_says_why_a_persons_verdict_became_a_comment`: module interface.
- `an_empty_approval_that_was_downgraded_says_why_it_cannot_be_posted`: module interface.
- `the_plan_attaches_the_review_to_the_full_head_sha`: module interface.
- `a_moved_head_fails_before_anything_else_is_read`: module interface.
- `approval_is_refused_while_own_threads_stay_open`: module interface.
- `approval_passes_when_the_review_resolves_the_threads_and_adds_new_comments`: module
  interface.
- `only_approval_is_guarded`: module interface.
- `resolving_a_thread_that_is_not_open_is_an_error`: module interface.
- `own_pull_requests_get_a_comment_review_with_their_inline_comments`: module interface.
- `the_guardrail_judges_the_requested_event_before_any_downgrade`: module interface.
- `comments_outside_the_diff_are_folded_into_the_body`: module interface.
- `an_unreadable_diff_is_an_error`: module interface.
- `without_permission_the_threads_are_listed_in_the_review_and_left_open`: module interface.
- `a_dry_run_without_permission_plans_the_same_review`: module interface.
- `the_note_follows_folded_comments_and_can_be_the_whole_body`: module interface.
- `without_verified_threads_a_review_says_nothing_about_resolving`: module interface.
- `without_permission_approval_is_guarded_as_before`: module interface.
- `a_review_is_posted_then_its_threads_are_resolved`: module interface.
- `a_dry_run_reads_and_plans_but_writes_nothing`: module interface.
- `a_failed_post_resolves_no_thread`: module interface.
- `an_unknown_post_outcome_says_the_review_may_exist_and_resolves_nothing`: module interface.
- `a_failed_resolution_reports_the_posted_review_and_still_tries_the_rest`: module interface.

## `src/secrets.rs`

- `memory_store_keeps_one_key_per_role`: module interface.
- `memory_store_reports_whether_a_key_is_stored`: module interface.
- `secret_debug_is_redacted`: module interface.
- `missing_entry_error_names_service_and_account`: missing seam for keyring error
  classification.
- `errors_carrying_secret_bytes_are_described_without_them`: missing seam for keyring error
  classification.
- `other_keyring_errors_keep_their_cause`: missing seam for keyring error classification.
- `unavailable_store_error_reports_why_it_failed_to_open`: missing seam for keyring error
  classification.

## `src/status.rs`

- `installed_role_mints_and_uninstalled_role_falls_back`: module interface.
- `keyring_failure_is_an_error_and_skips_the_forge_steps`: module interface.
- `forge_failure_is_an_error_not_a_fallback`: module interface.
- `missing_repository_still_checks_the_keyring`: module interface.
- `no_roles_is_an_error`: module interface.
