# The GPUI port: what is done and what is not

**Purpose:** every function and every test of the egui window, so that none is lost.
**Status:** live until egui is deleted, then deleted with it.
**Read when:** choosing the next view to port, and before deleting anything of egui's.

Doug, 2026-12-10: *"We are going to completely replace the egui UI with the gpui UI … one view
at a time … Include all functions."* (charter v1.24; `DECISIONS.md`, 2026-12-10.) **egui is
deleted only when every line here is checked.** A line is checked when the window in `hrw/gpui`
does it and a test there says so, or when the line says why it no longer applies.
`gpui/tests/port_list.rs` fails if a test of the egui window is missing from this list.

## Functions

### The window itself

- [x] Left panel with the model's source, coloured; divider; show and hide
- [x] Log, with Rumoca tracing
- [x] The stage tabs, their colours and hover texts; the sub-tabs, as the report has them
- [x] File → Open…, Reload, Quit; View → Left panel
- [x] Simulation: ▶, stop time, tolerance, Summary, Plots
- [ ] Simulation: the followed variable drawn gold in the plots
- [ ] Error summary on a stage that failed or was flagged
- [ ] Source: the lines the compiler blamed; links from source to stage views
- [ ] The notice line (what just happened, and refusals)
- [ ] File → Open library model…
- [ ] File → Settings… (text scale, library paths, specimen directory)
- [ ] Help → Using HRW…, About HRW…, Write diagnostic snapshot
- [ ] The model's purpose note, where the egui window shows one
- [ ] Copying text: select with the mouse, Ctrl+C

### Stage views

- [x] Summary, every stage
- [ ] Tree, every stage
- [ ] Instantiate: the instance view
- [ ] Flatten: Flat equations
- [ ] Flatten: Connections ▶
- [ ] DAE: Equations
- [ ] Simplify: Transforms
- [x] Structural: the equations and unknowns left over; Index reduction: the equations kept
- [ ] Structural: each left-over equation's link back to the DAE equation
- [ ] Index reduction: the reducer's search, under the Summary
- [ ] Structural and Index reduction: Spy-plot
- [ ] Structural and Index reduction: Incidence
- [ ] Matching ▶
- [ ] Tarjan ▶
- [ ] Tearing ▶
- [ ] Index reduction's animation ▶
- [ ] Events: pre() lowering ▶
- [ ] Playback controls: play, step, speed, seek, the place kept across tabs

### Asking and finding

- [ ] Point at something, and the whole model (`focus.json`)
- [ ] Question Bar (`question.json`)
- [ ] Find variable, follow a variable, step through where it occurs
- [ ] Right-click menus
- [ ] File → Export compilation report

### What Claude and VS Code drive

- [ ] `hrw://` links, every verb
- [ ] Screenshot requests (`screenshot-request.json`)
- [ ] The files published for Claude (`.hrw-bridge/`: stages, the view on screen, the action trail)
- [ ] Live debugging: arm a breakpoint, run a phase, step it
- [ ] `examples/capture_suite` against this window

### Proof that only a person or another machine can give

- [ ] Doug: dragging, resizing, look and feel on Fedora
- [ ] A build and a run on Windows

## Tests of the egui window

Tests in the view modules themselves (`tree.rs`, `incidence_view.rs`, `canvas.rs`, …) are
ported with their view and are not listed here.

### `src/ui_tests.rs`

- [ ] `a_rendered_frame_records_what_it_is_about_to_draw`
- [ ] `the_harness_renders_hrw_and_sees_widgets`
- [ ] `the_question_bar_is_present_in_every_state`
- [ ] `the_question_bar_spans_the_window_above_the_status_line`
- [ ] `the_bar_shows_context_not_advice`
- [ ] `the_three_context_categories_have_distinct_colours`
- [ ] `a_captured_selection_is_shown_quoted_and_claims_no_stage`
- [ ] `only_the_tab_row_starts_a_simulation_and_the_pane_says_so`
- [ ] `a_tree_opens_its_root_but_not_its_children`
- [ ] `a_lab_link_can_address_a_corpus_model`
- [ ] `the_load_verb_prefers_files_and_still_rejects_a_typo`
- [ ] `the_library_window_lists_the_corpus_and_opens_on_click`
- [ ] `the_background_names_both_the_specimen_and_the_stage`
- [ ] `the_background_names_the_stage_before_a_model_exists`
- [ ] `a_programmatic_source_scroll_keeps_the_left_margin`
- [ ] `the_status_bar_shows_the_notice_it_was_given`
- [ ] `the_status_bar_offers_the_idle_hint_when_there_is_no_notice`
- [x] `the_log_view_renders_every_entry_it_holds`: `tests/window.rs`: every_log_entry_is_in_the_log
- [ ] `an_empty_log_view_says_so_rather_than_rendering_blank`
- [ ] `the_source_view_says_when_nothing_is_selected`
- [ ] `an_unreadable_library_file_reports_why`
- [ ] `a_library_model_awaiting_its_source_is_not_told_to_select_one`
- [ ] `a_flagged_stage_shows_its_artifact_beside_its_error`
- [ ] `a_failed_stage_with_only_an_error_shows_no_tree`
- [ ] `showing_a_variable_in_source_marks_the_line_it_landed_on`
- [ ] `a_library_source_view_shows_its_text_and_names_its_file`
- [ ] `the_purpose_tab_says_where_a_missing_note_would_live`
- [ ] `the_purpose_tab_distinguishes_waiting_from_missing`
- [ ] `the_purpose_tab_says_when_nothing_is_selected`
- [x] `the_stage_tabs_are_visible_before_a_specimen_is_chosen`: `tests/window.rs`: a_tiny_window_does_not_teach_the_divider_a_new_split (checks every tab with no model open)
- [x] `the_split_opens_at_the_default_fraction`: `tests/window.rs`: a_tiny_window_does_not_teach_the_divider_a_new_split
- [x] `the_split_rescales_when_the_window_resizes`: `tests/window.rs`: panels_follow_the_divider_at_every_width
- [x] `a_restored_panel_width_does_not_survive_startup`: does not apply: GPUI stores no panel width, so there is none to restore
- [x] `the_stored_panel_width_matches_what_was_drawn`: does not apply: no width is stored; what is drawn is checked by panels_follow_the_divider_at_every_width
- [x] `reopening_the_left_panel_queues_a_split_reset`: does not apply: the split is never forgotten, so reopening needs no reset
- [x] `the_chrome_stays_on_screen_at_every_width`: `tests/window.rs`: panels_follow_the_divider_at_every_width
- [ ] `a_rendered_frame_publishes_the_current_view`
- [x] `the_left_panel_content_never_detaches_from_the_divider`: `tests/window.rs`: panels_follow_the_divider_at_every_width
- [x] `clicking_a_stage_tab_leaves_the_log_view`: `tests/window.rs`: every_stage_opens_with_the_reports_sub_tabs
- [ ] `clicking_a_stage_tab_reaches_the_question_bar`
- [ ] `the_log_button_returns_without_changing_the_stage`

### `src/app/tests.rs`

- [ ] `find_steps_cross_stages_and_land_in_the_tree`
- [ ] `a_typed_name_is_found_only_if_the_model_has_it`
- [ ] `the_empty_hint_names_only_gestures_that_are_available`
- [ ] `reselecting_the_same_specimen_keeps_the_context_but_switching_clears_it`
- [ ] `a_retained_point_that_no_longer_resolves_is_dropped_out_loud`
- [ ] `every_live_debug_variant_is_recognised_while_arming`
- [ ] `no_variant_enables_debug_without_its_data`
- [ ] `the_arming_badge_survives_the_frame_its_ack_lands`
- [ ] `every_point_and_follow_combination_emits_honestly`
- [ ] `finding_does_not_lose_the_point`
- [ ] `stage_and_specimen_captures_are_recorded_too`
- [ ] `the_point_remembers_its_own_stage`
- [ ] `prewarm_arms_awaits_ack_then_removes`
- [ ] `quitting_releases_an_armed_live_breakpoint`
- [ ] `a_finished_live_session_keeps_the_anchor_armed`
- [ ] `an_armed_verdict_starts_the_run_and_stays_quiet`
- [ ] `a_disabled_breakpoint_spawns_and_names_the_cause`
- [ ] `a_stale_bridge_reply_claims_nothing_and_names_its_fix`
- [ ] `a_timed_out_arm_claims_nothing_and_says_so`
- [ ] `declaring_classes_resolves_a_component_type`
- [ ] `clearing_the_point_emits_nothing_not_the_current_stage`
- [ ] `set_tracked_identifier_toggles_and_strips_der`
- [ ] `source_scroll_is_armed_only_when_the_tracked_identifier_changes`
- [ ] `read_purpose_extracts_hint`
- [ ] `read_purpose_returns_none_for_missing_file`
- [ ] `every_specimen_has_a_purpose_comment`
- [ ] `the_file_the_dialog_returns_is_opened`
- [ ] `the_source_links_into_the_stage_view_on_screen`
- [ ] `a_dae_equation_click_stays_in_the_sheet`
- [ ] `a_tree_only_stage_opens_on_its_summary`
- [x] `last_successful_stage_selects_furthest_ok`: `src/session.rs`: a_compile_lands_on_the_furthest_good_stage
- [x] `last_successful_stage_falls_back_to_parse`: `src/session.rs`: a_compile_lands_on_the_furthest_good_stage
- [x] `last_successful_stage_lands_on_a_flag_and_skips_a_failure`: `src/session.rs`: a_compile_lands_on_the_furthest_good_stage
- [ ] `previous_stage_value_parse_is_none`
- [ ] `previous_stage_value_instantiate_returns_resolve`
- [ ] `stage_name_exhaustive`
- [ ] `parse_library_paths_splits_lines`
- [ ] `parse_library_paths_trims_whitespace`
- [ ] `parse_library_paths_skips_blank_lines`
- [ ] `parse_library_paths_empty_text`
- [ ] `a_successful_point_is_silent`
- [ ] `a_debug_point_still_tells_the_user_what_to_do`
- [ ] `a_failed_emission_is_never_silent`
- [ ] `clearing_the_point_reaches_the_file_the_hook_reads`
- [ ] `a_question_is_not_overwritten_by_a_later_click`
- [ ] `a_question_that_was_not_written_stays_in_the_field`
- [ ] `report_cache_invalidated_on_stage_switch`
- [ ] `a_replay_keeps_its_place_across_a_stage_switch`
- [ ] `a_stranded_structural_sub_view_does_not_take_over_another_stage`
- [ ] `report_cache_preserved_for_same_stage`
- [ ] `every_animation_pane_reports_having_nothing_to_show`
- [ ] `an_animation_built_from_an_empty_report_says_the_model_has_none`
- [x] `drain_worker_libraries_ok_updates_status`: `src/session.rs`: library_loading_is_reported
- [x] `drain_worker_libraries_err_updates_status`: `src/session.rs`: library_loading_is_reported
- [x] `drain_worker_compile_progress_updates_stages_for_current_specimen`: `src/session.rs`: progress_is_only_for_the_model_on_screen
- [x] `drain_worker_compile_progress_ignored_for_stale_specimen`: `src/session.rs`: progress_is_only_for_the_model_on_screen
- [ ] `drain_worker_compile_progress_drops_views_built_from_the_previous_report`
- [x] `drain_worker_compile_progress_does_not_claim_the_compile_finished`: `src/session.rs`: progress_is_only_for_the_model_on_screen
- [ ] `drain_worker_def_tree_keeps_the_indicator_for_a_request_still_in_flight`
- [ ] `drain_worker_compiled_clears_caches_and_updates_state`
- [x] `drain_worker_compiled_stale_path_ignored`: `tests/window.rs`: a_late_answer_for_the_last_model_is_dropped
- [ ] `drain_worker_compiled_applies_pending_stage`
- [x] `drain_worker_compiled_falls_back_without_pending_stage`: `tests/window.rs`: every_stage_opens_with_the_reports_sub_tabs
- [x] `drain_worker_compiled_preserves_log_view`: `tests/window.rs`: the_end_of_a_compile_does_not_take_a_reader_off_the_log
- [ ] `the_simulation_bridge_file_follows_the_data`
- [x] `drain_worker_simulated_ok_stores_data`: `tests/window.rs`: a_run_shows_its_plots
- [ ] `the_copy_catcher_runs_after_plugins_registered_before_it`
- [x] `a_running_simulation_is_announced_in_the_pane`: `tests/window.rs`: a_run_shows_its_plots
- [x] `a_finished_run_opens_on_its_summary_and_plots_leaves_it`: `tests/window.rs`: a_run_shows_its_plots
- [x] `drain_worker_simulated_err_stores_error`: `tests/window.rs`: a_failed_run_says_why
- [x] `drain_worker_log_appends_entry`: `tests/window.rs`: every_log_entry_is_in_the_log
- [ ] `link_verbs_declare_whether_they_need_a_specimen`
- [ ] `parse_hrw_link_lab_and_station`
- [ ] `parse_hrw_link_load_specimen`
- [ ] `parse_hrw_link_breakpoint_validates_the_anchor_name`
- [ ] `arming_a_breakpoint_does_not_require_a_specimen`
- [ ] `parse_hrw_link_switch_stage`
- [ ] `parse_hrw_link_load_and_switch`
- [ ] `parse_hrw_link_invalid_stage`
- [ ] `parse_hrw_link_not_hrw_scheme`
- [ ] `parse_hrw_link_doc_keeps_a_nested_path`
- [ ] `parse_hrw_link_src_keeps_a_deep_path_and_its_symbol`
- [x] `a_pinned_panel_width_does_not_overwrite_the_chosen_split`: `tests/window.rs`: a_tiny_window_does_not_teach_the_divider_a_new_split
- [ ] `extract_hrw_links_from_markdown`
- [ ] `extract_hrw_links_deduplicates`
- [ ] `extract_hrw_links_skips_placeholders_and_bare_verbs`
- [ ] `every_lab_link_survives_extraction_and_parsing`
- [ ] `a_fired_link_hook_is_consumed_and_does_not_mask_later_links`
- [ ] `stage_kind_from_slug_round_trips`
- [ ] `a_scratch_specimen_is_listed_and_marked`
- [ ] `a_scratch_specimen_cannot_shadow_a_curated_one`
- [ ] `find_specimen_matches_by_filename`
- [ ] `find_specimen_returns_none_for_missing`
- [ ] `find_specimen_does_not_match_substring`
- [ ] `a_link_can_point_at_a_source_line`
- [ ] `only_an_unrescuable_model_gets_its_source_blamed`
- [ ] `a_link_can_address_a_sub_view`
- [ ] `every_capture_view_name_round_trips_as_a_link_slug`
- [ ] `every_capture_noun_is_reachable_by_a_link`
- [ ] `every_stage_round_trips_between_capture_and_link`
- [ ] `lab_catalogue_is_current`
- [ ] `lab_citations_name_a_real_lab_and_a_real_station`
- [ ] `node_pointing_fixture_paths_exist_in_the_real_ir`
- [ ] `fixture_labs_reference_files_that_exist`
- [ ] `fixture_lab_links_all_resolve`
- [ ] `every_lab_link_round_trips_through_describe`
- [ ] `every_lab_sub_view_link_is_available_for_its_specimen`
- [ ] `every_sub_view_link_defers_through_pending_sub_view`
- [ ] `a_seek_that_never_lands_expires`
- [ ] `the_compile_outcome_names_the_first_failure`
- [ ] `a_recorded_link_round_trips_to_the_same_link`
- [ ] `every_sub_view_slug_round_trips`
- [ ] `a_node_link_marks_the_row_until_doug_moves_on`
- [ ] `a_link_can_point_at_a_node`
- [ ] `a_frame_link_round_trips_through_the_parser`
- [ ] `a_link_into_a_non_report_stage_applies_its_sub_view`
- [ ] `a_frame_link_into_flatten_connections_navigates`
- [ ] `links_into_events_and_initialization_apply_their_sub_views`
- [ ] `a_link_to_a_sub_view_this_model_lacks_is_refused`
- [ ] `a_lab_link_says_the_labs_are_no_longer_shown`
- [ ] `a_sub_view_link_for_another_stage_is_not_refused`
- [ ] `a_fixture_lab_really_does_contain_a_mode_switching_station`
- [ ] `a_node_link_reaches_every_stage_including_the_tree_only_ones`
- [ ] `a_station_needing_a_specimen_refuses_without_one`
- [ ] `a_sub_view_is_available_only_when_its_tab_is`
- [ ] `a_sub_view_with_no_tab_is_clamped_and_reported`
- [ ] `a_sub_view_that_has_a_tab_is_left_alone`
- [ ] `the_clamp_does_not_touch_a_non_report_stage`
- [ ] `the_system_modeler_verb_stands_alone`
- [ ] `the_notebook_verb_needs_a_name`
- [ ] `a_code_span_mention_is_not_extracted_as_a_link`
- [ ] `a_link_can_set_the_follow`
- [ ] `a_follow_link_sets_while_a_click_toggles`
- [ ] `a_simulate_link_parses_with_and_without_a_stop_time`
- [ ] `the_simulate_link_and_the_slider_share_one_range`
- [ ] `a_refused_simulate_link_leaves_the_slider_alone`
- [ ] `a_frame_link_and_the_frame_counter_agree`
- [ ] `a_link_can_seek_to_a_frame`
- [ ] `a_link_can_aim_at_an_equation`
- [ ] `sub_view_slugs_are_stage_scoped`
- [ ] `link_slugs_and_capture_names_are_the_same_vocabulary`
- [ ] `purpose_note_hrw_links_are_valid`
- [x] `open_resets_all_specimen_state`: `tests/window.rs`: a_late_answer_for_the_last_model_is_dropped
- [ ] `the_diagnostic_snapshot_names_the_sub_view`
- [ ] `leaving_a_published_view_removes_the_file`
- [ ] `republishing_the_same_view_is_a_no_op`
- [ ] `view_published_is_null_when_no_file_was_written`
- [ ] `an_equation_link_marks_the_incidence_row`
- [ ] `extending_the_verb_did_not_break_the_camera_aim`
- [ ] `a_look_link_to_the_loaded_specimen_switches_without_recompiling`
- [ ] `a_look_link_to_a_different_specimen_still_compiles`
- [ ] `a_right_click_on_a_selection_keeps_it_alive_and_copy_yields_the_text`
- [ ] `a_copy_pushed_after_the_label_draws_is_lost`
- [ ] `a_finished_drag_copies_and_a_plain_click_does_not`
- [ ] `a_release_arrives_without_its_press_origin`
- [ ] `a_press_inside_an_open_menu_leaves_the_menu_open`
- [ ] `every_offered_sub_view_has_something_to_draw`
- [ ] `a_flagged_stage_the_pipeline_survived_is_not_a_failure`
- [ ] `a_failed_final_stage_is_a_stop_not_a_flag`
- [ ] `a_flagged_stop_is_where_the_tabs_land`
- [ ] `the_emitted_capture_reports_a_flag_as_a_flag`
- [ ] `an_opened_window_settles_instead_of_growing_every_frame`
- [ ] `an_opened_windows_title_bar_spans_the_window`
- [ ] `a_settings_row_does_not_swallow_the_dialog`
- [ ] `every_floating_window_is_reachable_by_link`
- [ ] `the_default_paths_use_one_kind_of_separator`
- [ ] `export_writes_the_loaded_compile_and_reports_the_open`
- [ ] `the_def_index_labels_only_the_stage_that_issued_it`
- [ ] `an_export_waits_for_the_simulation_and_carries_it`
- [x] `a_stage_opens_on_its_summary_and_tree_is_one_tab_away`: `tests/window.rs`: every_stage_opens_with_the_reports_sub_tabs
- [ ] `links_into_a_stage_leave_its_summary_and_a_new_model_drops_old_summaries`
- [ ] `a_simulation_summary_link_is_refused`
- [ ] `source_line_links_follow_the_view_on_screen_not_one_under_summary`
