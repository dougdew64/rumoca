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
- [x] Simulation: the followed variable drawn gold in the plots
- [x] *What went wrong*, on a stage that failed or was flagged
- [x] Source: the lines the compiler blamed
- [x] Source: line-number links to the DAE's and Flatten's equations
- [x] The notice line (what just happened, and refusals)
- [x] File → Open library model…
- [x] File → Settings… (text scale, library paths, specimen directory)
- [x] Help → Using HRW…, About HRW…, Write diagnostic snapshot
- [x] The model's purpose note, where the egui window shows one
- [ ] Copying text: select with the mouse, Ctrl+C

### Stage views

- [x] Summary, every stage
- [x] Tree, every stage: hover texts, *Copy*, *Show in the Modelica source*
- [x] Tree: Point at, Follow (and the followed variable marked), the debugger entry
- [x] Tree: Go to class
- [x] Instantiate: the instance view
- [x] Flatten: Flat equations
- [x] Flatten: Connections ▶
- [x] DAE: Equations
- [x] Simplify: Transforms, with each rewritten equation's link back to the DAE
- [x] Structural: the equations and unknowns left over; Index reduction: the equations kept
- [x] Structural: each left-over equation's link back to the DAE equation
- [x] Index reduction: the reducer's search, under the Summary
- [x] Structural and Index reduction: Spy-plot
- [x] Structural and Index reduction: Incidence
- [x] Matching ▶
- [x] Tarjan ▶ (the tab is called BLT ▶)
- [x] Tearing ▶
- [x] Index reduction's animation ▶
- [x] Events: pre() lowering ▶
- [x] Playback controls: play, step, speed, seek, the place kept across tabs

### Asking and finding

- [x] Point at a tree row, a stage, the whole model (`focus.json`)
- [ ] Point at selected text
- [x] Question Bar (`question.json`)
- [x] Find variable, follow a variable, step through where it occurs
- [x] Right-click menus, in trees
- [x] File → Export compilation report

### What Claude and VS Code drive

- [x] `hrw://` links, every verb
- [x] Screenshot requests (`screenshot-request.json`): the links are followed in the live
  window and the reply says what happened. No picture: GPUI cannot photograph a live window
  on Linux. `examples/shot.rs` draws the same links to a picture
- [x] The files published for Claude: the stages, the action trail, `session.json`
- [x] `view.json`, the view on screen
- [x] Live debugging: Debug on Matching, BLT, Tearing, Index reduction and Connections ▶.
  `gpui/scripts/live_proof.sh` steps the real window under `lldb` on an invisible GNOME
  desktop. *Still for Doug: one press of Debug with VS Code's own debugger*
- [ ] `examples/capture_suite` against this window

### Proof that only a person or another machine can give

- [ ] Doug: dragging, resizing, look and feel on Fedora
- [ ] A build and a run on Windows

## Tests of the egui window

Those of the window first, then those inside each drawing file, as `file::test`. A test of
logic that survives egui moves with that logic; check it off as *moves unchanged*.

### `src/ui_tests.rs`

- [ ] `a_rendered_frame_records_what_it_is_about_to_draw`
- [ ] `the_harness_renders_hrw_and_sees_widgets`
- [x] `the_question_bar_is_present_in_every_state`: `tests/window.rs`: a_question_carries_what_is_pointed_at, each_way_of_pointing_reaches_the_file
- [x] `the_question_bar_spans_the_window_above_the_status_line`: `tests/window.rs`: the_text_field_edits_whole_letters
- [ ] `the_bar_shows_context_not_advice`
- [ ] `the_three_context_categories_have_distinct_colours`
- [ ] `a_captured_selection_is_shown_quoted_and_claims_no_stage`
- [ ] `only_the_tab_row_starts_a_simulation_and_the_pane_says_so`
- [x] `a_tree_opens_its_root_but_not_its_children`: `tests/window.rs`: a_tree_opens_by_click_and_by_key
- [x] `a_lab_link_can_address_a_corpus_model`: `tests/window.rs`: a_link_waits_for_the_compile_it_needs
- [x] `the_load_verb_prefers_files_and_still_rejects_a_typo`: `tests/window.rs`: a_link_that_cannot_be_followed_says_why, a_link_waits_for_the_compile_it_needs
- [x] `the_library_window_lists_the_corpus_and_opens_on_click`: `tests/window.rs`: a_library_model_is_found_and_opened
- [ ] `the_background_names_both_the_specimen_and_the_stage`
- [ ] `the_background_names_the_stage_before_a_model_exists`
- [ ] `a_programmatic_source_scroll_keeps_the_left_margin`
- [x] `the_status_bar_shows_the_notice_it_was_given`: `tests/window.rs`: a_question_carries_what_is_pointed_at
- [ ] `the_status_bar_offers_the_idle_hint_when_there_is_no_notice`
- [x] `the_log_view_renders_every_entry_it_holds`: `tests/window.rs`: every_log_entry_is_in_the_log
- [ ] `an_empty_log_view_says_so_rather_than_rendering_blank`
- [ ] `the_source_view_says_when_nothing_is_selected`
- [ ] `an_unreadable_library_file_reports_why`
- [ ] `a_library_model_awaiting_its_source_is_not_told_to_select_one`
- [x] `a_flagged_stage_shows_its_artifact_beside_its_error`: `tests/window.rs`: a_failed_compile_says_where_and_why
- [ ] `a_failed_stage_with_only_an_error_shows_no_tree`
- [x] `showing_a_variable_in_source_marks_the_line_it_landed_on`: `tests/window.rs`: a_rows_menu_copies_and_leads_to_the_source
- [ ] `a_library_source_view_shows_its_text_and_names_its_file`
- [x] `the_purpose_tab_says_where_a_missing_note_would_live`: `models.rs`: no_purpose_note_says_why
- [x] `the_purpose_tab_distinguishes_waiting_from_missing`: `models.rs`: no_purpose_note_says_why
- [x] `the_purpose_tab_says_when_nothing_is_selected`: `models.rs`: no_purpose_note_says_why
- [x] `the_stage_tabs_are_visible_before_a_specimen_is_chosen`: `tests/window.rs`: a_tiny_window_does_not_teach_the_divider_a_new_split (checks every tab with no model open)
- [x] `the_split_opens_at_the_default_fraction`: `tests/window.rs`: a_tiny_window_does_not_teach_the_divider_a_new_split
- [x] `the_split_rescales_when_the_window_resizes`: `tests/window.rs`: panels_follow_the_divider_at_every_width
- [x] `a_restored_panel_width_does_not_survive_startup`: does not apply: GPUI stores no panel width, so there is none to restore
- [x] `the_stored_panel_width_matches_what_was_drawn`: does not apply: no width is stored; what is drawn is checked by panels_follow_the_divider_at_every_width
- [x] `reopening_the_left_panel_queues_a_split_reset`: does not apply: the split is never forgotten, so reopening needs no reset
- [x] `the_chrome_stays_on_screen_at_every_width`: `tests/window.rs`: panels_follow_the_divider_at_every_width
- [x] `a_rendered_frame_publishes_the_current_view`: `tests/window.rs`: the_view_on_screen_is_published
- [x] `the_left_panel_content_never_detaches_from_the_divider`: `tests/window.rs`: panels_follow_the_divider_at_every_width
- [x] `clicking_a_stage_tab_leaves_the_log_view`: `tests/window.rs`: every_stage_opens_with_the_reports_sub_tabs
- [x] `clicking_a_stage_tab_reaches_the_question_bar`: `tests/window.rs`: each_way_of_pointing_reaches_the_file
- [ ] `the_log_button_returns_without_changing_the_stage`

### `src/app/tests.rs`

- [x] `find_steps_cross_stages_and_land_in_the_tree`: `tests/window.rs`: the_arrows_visit_every_mention_and_wrap
- [x] `a_typed_name_is_found_only_if_the_model_has_it`: `tests/window.rs`: an_unknown_name_is_refused
- [ ] `the_empty_hint_names_only_gestures_that_are_available`
- [x] `reselecting_the_same_specimen_keeps_the_context_but_switching_clears_it`: `tests/window.rs`: a_point_keeps_its_stage_until_another_model_is_opened
- [ ] `a_retained_point_that_no_longer_resolves_is_dropped_out_loud`
- [x] `every_live_debug_variant_is_recognised_while_arming`: `tests/window.rs`: a_live_run_shows_the_steps_the_compile_took, connections_run_live_on_the_compiler_thread
- [x] `no_variant_enables_debug_without_its_data`: the button is only on a replay, which has its data; `live_debug.rs`: LiveKind::refusal says the rest
- [x] `the_arming_badge_survives_the_frame_its_ack_lands`: `tests/window.rs`: a_live_run_shows_the_steps_the_compile_took
- [ ] `every_point_and_follow_combination_emits_honestly`
- [ ] `finding_does_not_lose_the_point`
- [x] `stage_and_specimen_captures_are_recorded_too`: `tests/window.rs`: each_way_of_pointing_reaches_the_file
- [x] `the_point_remembers_its_own_stage`: `tests/window.rs`: a_point_keeps_its_stage_until_another_model_is_opened
- [x] `prewarm_arms_awaits_ack_then_removes`: `tests/window.rs`: connections_run_live_on_the_compiler_thread
- [x] `quitting_releases_an_armed_live_breakpoint`: `tests/window.rs`: quitting_takes_the_breakpoint_away
- [x] `a_finished_live_session_keeps_the_anchor_armed`: `tests/window.rs`: a_live_run_shows_the_steps_the_compile_took
- [x] `an_armed_verdict_starts_the_run_and_stays_quiet`: `tests/window.rs`: a_live_run_shows_the_steps_the_compile_took
- [x] `a_disabled_breakpoint_spawns_and_names_the_cause`: `tests/window.rs`: a_run_that_will_not_stop_says_why
- [x] `a_stale_bridge_reply_claims_nothing_and_names_its_fix`: `live_debug.rs`: only_an_armed_answer_is_armed
- [x] `a_timed_out_arm_claims_nothing_and_says_so`: `live_debug.rs`: silence_is_not_an_answer
- [ ] `declaring_classes_resolves_a_component_type`
- [x] `clearing_the_point_emits_nothing_not_the_current_stage`: `tests/window.rs`: each_way_of_pointing_reaches_the_file
- [x] `set_tracked_identifier_toggles_and_strips_der`: `tests/window.rs`: names_can_be_clicked_to_follow_them
- [ ] `source_scroll_is_armed_only_when_the_tracked_identifier_changes`
- [ ] `read_purpose_extracts_hint`
- [ ] `read_purpose_returns_none_for_missing_file`
- [ ] `every_specimen_has_a_purpose_comment`
- [ ] `the_file_the_dialog_returns_is_opened`
- [x] `the_source_links_into_the_stage_view_on_screen`: `tests/window.rs`: the_equation_sheet_goes_both_ways
- [x] `a_dae_equation_click_stays_in_the_sheet`: `tests/window.rs`: the_equation_sheet_goes_both_ways
- [ ] `a_tree_only_stage_opens_on_its_summary`
- [x] `last_successful_stage_selects_furthest_ok`: `src/session.rs`: a_compile_lands_on_the_furthest_good_stage
- [x] `last_successful_stage_falls_back_to_parse`: `src/session.rs`: a_compile_lands_on_the_furthest_good_stage
- [x] `last_successful_stage_lands_on_a_flag_and_skips_a_failure`: `src/session.rs`: a_compile_lands_on_the_furthest_good_stage
- [ ] `previous_stage_value_parse_is_none`
- [ ] `previous_stage_value_instantiate_returns_resolve`
- [ ] `stage_name_exhaustive`
- [x] `parse_library_paths_splits_lines`: `tests/window.rs`: settings_say_what_they_found
- [x] `parse_library_paths_trims_whitespace`: `tests/window.rs`: settings_say_what_they_found
- [x] `parse_library_paths_skips_blank_lines`: `tests/window.rs`: settings_say_what_they_found
- [x] `parse_library_paths_empty_text`: `tests/window.rs`: settings_say_what_they_found
- [ ] `a_successful_point_is_silent`
- [x] `a_debug_point_still_tells_the_user_what_to_do`: `tests/window.rs`: each_way_of_pointing_reaches_the_file
- [ ] `a_failed_emission_is_never_silent`
- [x] `clearing_the_point_reaches_the_file_the_hook_reads`: `tests/window.rs`: each_way_of_pointing_reaches_the_file
- [ ] `a_question_is_not_overwritten_by_a_later_click`
- [ ] `a_question_that_was_not_written_stays_in_the_field`
- [ ] `report_cache_invalidated_on_stage_switch`
- [x] `a_replay_keeps_its_place_across_a_stage_switch`: `tests/window.rs`: a_replay_plays_and_steps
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
- [x] `drain_worker_def_tree_keeps_the_indicator_for_a_request_still_in_flight`: `tests/window.rs`: a_class_is_gone_to_and_come_back_from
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
- [x] `a_link_can_point_at_a_source_line`: `tests/window.rs`: links_reach_places_in_the_model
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
- [x] `every_sub_view_link_defers_through_pending_sub_view`: `tests/window.rs`: a_link_waits_for_the_compile_it_needs
- [ ] `a_seek_that_never_lands_expires`
- [ ] `the_compile_outcome_names_the_first_failure`
- [ ] `a_recorded_link_round_trips_to_the_same_link`
- [ ] `every_sub_view_slug_round_trips`
- [x] `a_node_link_marks_the_row_until_doug_moves_on`: `tests/window.rs`: links_reach_places_in_the_model
- [x] `a_link_can_point_at_a_node`: `tests/window.rs`: links_reach_places_in_the_model
- [ ] `a_frame_link_round_trips_through_the_parser`
- [ ] `a_link_into_a_non_report_stage_applies_its_sub_view`
- [ ] `a_frame_link_into_flatten_connections_navigates`
- [ ] `links_into_events_and_initialization_apply_their_sub_views`
- [x] `a_link_to_a_sub_view_this_model_lacks_is_refused`: `tests/window.rs`: links_reach_places_in_the_model
- [x] `a_lab_link_says_the_labs_are_no_longer_shown`: `tests/window.rs`: a_link_that_cannot_be_followed_says_why
- [ ] `a_sub_view_link_for_another_stage_is_not_refused`
- [ ] `a_fixture_lab_really_does_contain_a_mode_switching_station`
- [ ] `a_node_link_reaches_every_stage_including_the_tree_only_ones`
- [x] `a_station_needing_a_specimen_refuses_without_one`: `tests/window.rs`: a_link_that_cannot_be_followed_says_why
- [ ] `a_sub_view_is_available_only_when_its_tab_is`
- [ ] `a_sub_view_with_no_tab_is_clamped_and_reported`
- [ ] `a_sub_view_that_has_a_tab_is_left_alone`
- [ ] `the_clamp_does_not_touch_a_non_report_stage`
- [ ] `the_system_modeler_verb_stands_alone`
- [ ] `the_notebook_verb_needs_a_name`
- [ ] `a_code_span_mention_is_not_extracted_as_a_link`
- [x] `a_link_can_set_the_follow`: `tests/window.rs`: links_reach_places_in_the_model
- [x] `a_follow_link_sets_while_a_click_toggles`: `tests/window.rs`: links_reach_places_in_the_model
- [ ] `a_simulate_link_parses_with_and_without_a_stop_time`
- [ ] `the_simulate_link_and_the_slider_share_one_range`
- [x] `a_refused_simulate_link_leaves_the_slider_alone`: `tests/window.rs`: links_reach_places_in_the_model
- [x] `a_frame_link_and_the_frame_counter_agree`: `tests/window.rs`: links_reach_places_in_the_model
- [x] `a_link_can_seek_to_a_frame`: `tests/window.rs`: links_reach_places_in_the_model
- [x] `a_link_can_aim_at_an_equation`: `tests/window.rs`: links_reach_places_in_the_model
- [ ] `sub_view_slugs_are_stage_scoped`
- [ ] `link_slugs_and_capture_names_are_the_same_vocabulary`
- [ ] `purpose_note_hrw_links_are_valid`
- [x] `open_resets_all_specimen_state`: `tests/window.rs`: a_late_answer_for_the_last_model_is_dropped
- [ ] `the_diagnostic_snapshot_names_the_sub_view`
- [x] `leaving_a_published_view_removes_the_file`: `tests/window.rs`: the_view_on_screen_is_published
- [ ] `republishing_the_same_view_is_a_no_op`
- [ ] `view_published_is_null_when_no_file_was_written`
- [ ] `an_equation_link_marks_the_incidence_row`
- [x] `extending_the_verb_did_not_break_the_camera_aim`: `tests/window.rs`: links_reach_places_in_the_model
- [x] `a_look_link_to_the_loaded_specimen_switches_without_recompiling`: `tests/window.rs`: a_link_waits_for_the_compile_it_needs
- [x] `a_look_link_to_a_different_specimen_still_compiles`: `tests/window.rs`: a_link_waits_for_the_compile_it_needs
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
- [x] `an_opened_window_settles_instead_of_growing_every_frame`: `tests/window.rs`: every_dialog_opens_fits_and_closes (GPUI computes every size from the top down, so nothing can grow by being measured)
- [x] `an_opened_windows_title_bar_spans_the_window`: `tests/window.rs`: every_dialog_opens_fits_and_closes
- [x] `a_settings_row_does_not_swallow_the_dialog`: `tests/window.rs`: every_dialog_opens_fits_and_closes
- [x] `every_floating_window_is_reachable_by_link`: `tests/window.rs`: every_dialog_opens_fits_and_closes
- [ ] `the_default_paths_use_one_kind_of_separator`
- [x] `export_writes_the_loaded_compile_and_reports_the_open`: `tests/window.rs`: a_report_is_exported_with_its_run
- [ ] `the_def_index_labels_only_the_stage_that_issued_it`
- [x] `an_export_waits_for_the_simulation_and_carries_it`: `tests/window.rs`: a_report_is_exported_with_its_run
- [x] `a_stage_opens_on_its_summary_and_tree_is_one_tab_away`: `tests/window.rs`: every_stage_opens_with_the_reports_sub_tabs
- [ ] `links_into_a_stage_leave_its_summary_and_a_new_model_drops_old_summaries`
- [ ] `a_simulation_summary_link_is_refused`
- [x] `source_line_links_follow_the_view_on_screen_not_one_under_summary`: `tests/window.rs`: the_equation_sheet_goes_both_ways

### `src/artifact_pane.rs`

- [ ] `artifact_pane::a_flagged_stage_shows_its_error_beside_its_artifact`
- [ ] `artifact_pane::a_failed_stage_shows_the_summary_alone`
- [ ] `artifact_pane::only_a_value_with_more_than_an_error_has_content_beside_it`
- [ ] `artifact_pane::an_unresolvable_link_is_reported_and_the_artifact_still_draws`
- [ ] `artifact_pane::a_resolvable_link_is_not_reported`
- [ ] `artifact_pane::a_stage_with_no_value_says_which_kind_of_nothing_it_is`
- [ ] `artifact_pane::an_unresolvable_node_path_is_reported`

### `src/canvas.rs`

- [ ] `canvas::a_canvas_refits_when_its_column_narrows`
- [ ] `canvas::a_wrapped_line_above_a_canvas_does_not_refit_it`
- [ ] `canvas::to_screen_to_world_round_trip`
- [ ] `canvas::to_screen_origin_maps_pan_to_rect_min`
- [ ] `canvas::to_screen_rect_preserves_size`
- [ ] `canvas::zoom_accessor_returns_view_zoom`
- [ ] `canvas::to_world_at_rect_min_equals_pan`
- [ ] `canvas::to_screen_rect_round_trip`
- [ ] `canvas::pan_to_center_puts_the_target_in_the_middle`
- [ ] `canvas::centring_at_different_zooms_keeps_the_target_centred`
- [x] `canvas::an_aim_request_is_one_shot`: `views/camera.rs`: only_what_is_on_screen_is_visible (`settle` takes the aim)
- [ ] `canvas::canvas_default_requests_fit`
- [ ] `canvas::a_wrapped_line_of_text_does_not_trigger_a_refit`
- [ ] `canvas::a_real_resize_still_triggers_a_refit`
- [ ] `canvas::a_slow_vertical_drag_accumulates_to_a_refit`
- [ ] `canvas::a_never_fitted_canvas_reports_no_size_change`
- [ ] `canvas::request_fit_sets_flag`
- [ ] `canvas::cell_rect_is_one_by_one_world_unit`
- [ ] `canvas::draw_grid_skips_low_zoom`

### `src/connection_anim.rs`

- [ ] `connection_anim::no_connections_is_stated`
- [ ] `connection_anim::the_potential_flow_asymmetry_is_explained_not_just_counted`
- [ ] `connection_anim::transitivity_is_called_out_only_when_it_shows`
- [ ] `connection_anim::no_unconnected_flows_reads_as_a_result`
- [ ] `connection_anim::every_step_renders`
- [ ] `connection_anim::the_capture_carries_the_set_and_the_running_totals`
- [ ] `connection_anim::a_non_set_frame_carries_no_membership`
- [ ] `connection_anim::a_model_with_no_connections_is_empty`
- [ ] `connection_anim::each_kind_gets_its_own_lane`
- [ ] `connection_anim::a_set_gains_its_equations_only_when_that_frame_is_reached`
- [ ] `connection_anim::lanes_never_show_past_the_cursor`
- [ ] `connection_anim::no_frames_means_no_lanes`
- [x] `connection_anim::live_frames_reach_the_animation_and_move_the_cursor`: `tests/window.rs`: a_live_run_shows_the_steps_the_compile_took
- [x] `connection_anim::a_finished_live_session_reports_itself`: `tests/window.rs`: connections_run_live_on_the_compiler_thread

### `src/equation_sheet_view.rs`

- [ ] `equation_sheet_view::the_family_heading_totals_every_group_in_the_family`
- [ ] `equation_sheet_view::the_family_heading_is_drawn_once_for_the_whole_run`
- [ ] `equation_sheet_view::an_equation_row_reports_its_index_and_toggles_off_when_already_highlighted`
- [ ] `equation_sheet_view::a_variable_name_reports_itself`
- [ ] `equation_sheet_view::no_sheet_says_so`
- [ ] `equation_sheet_view::a_selected_equation_shows_its_input_and_links_back_to_it`
- [ ] `equation_sheet_view::without_origins_the_hint_does_not_promise_them`

### `src/error_summary.rs`

- [ ] `error_summary::a_structural_stage_with_no_error_object_states_the_absence`
- [ ] `error_summary::a_structural_stage_with_an_error_object_renders_the_summary`
- [ ] `error_summary::the_singularity_grid_needs_all_four_counts`
- [ ] `error_summary::a_minimal_error_renders_no_block_the_compiler_did_not_supply`
- [ ] `error_summary::the_singular_heading_names_the_stage_that_failed`

### `src/find_bar.rs`

- [x] `find_bar::the_counts_are_the_reports_counts`: moves unchanged; it is in `src/finding.rs` now
- [x] `find_bar::stepping_crosses_stages_in_pipeline_order`: moves unchanged; it is in `src/finding.rs` now
- [x] `find_bar::the_source_comes_first`: moves unchanged; it is in `src/finding.rs` now
- [ ] `find_bar::a_generated_pre_slot_is_named_generated_rather_than_declared`
- [ ] `find_bar::the_declaring_class_is_reported_by_name`
- [ ] `find_bar::typing_and_choosing_a_suggestion_are_reported`
- [x] `find_bar::new_stages_recompute_the_matches`: moves unchanged; it is in `src/finding.rs` now

### `src/flatten_readable.rs`

- [ ] `flatten_readable::a_connect_an_equation_or_a_count_lights_what_flatten_made_of_it`

### `src/incidence_view.rs`

- [ ] `incidence_view::parse_and_hit_test`
- [ ] `incidence_view::empty_incidence_returns_none`
- [ ] `incidence_view::matching_overlay_resolves_names_to_indices`
- [ ] `incidence_view::a_structured_family_block_is_one_single_block_per_row`
- [ ] `incidence_view::col_matched_tracks_matched_columns`
- [ ] `incidence_view::no_matching_field_yields_all_unmatched`
- [ ] `incidence_view::caption_shows_rank_deficiency`
- [ ] `incidence_view::caption_shows_full_rank`
- [ ] `incidence_view::blt_scalar_block_parsed`
- [ ] `incidence_view::blt_coupled_block_parsed`
- [ ] `incidence_view::equation_texts_parsed_from_json`
- [ ] `incidence_view::equation_texts_fallback_to_names_when_missing`
- [ ] `incidence_view::unresolvable_matching_names_silently_skipped`
- [ ] `incidence_view::a_report_that_reads_cleanly_has_no_problems`
- [ ] `incidence_view::a_non_numeric_column_index_is_reported_not_dropped`
- [ ] `incidence_view::an_unresolvable_matching_pair_is_reported`
- [ ] `incidence_view::a_blt_block_with_unresolvable_members_is_reported`
- [ ] `incidence_view::the_published_matrix_carries_this_matrix`
- [ ] `incidence_view::the_parsers_complaints_are_published`

### `src/instance_anatomy.rs`

- [ ] `instance_anatomy::choosing_a_part_shows_its_anatomy`

### `src/log_view.rs`

- [ ] `log_view::level_prefixes_have_consistent_column_width`
- [ ] `log_view::level_prefix_all_variants_covered`
- [ ] `log_view::level_prefix_stage_start_has_play_symbol`
- [ ] `log_view::level_prefix_stage_end_has_checkmark`

### `src/matching_anim.rs`

- [ ] `matching_anim::each_step_marks_what_egui_paints`
- [ ] `matching_anim::frames_from_a_different_system_fall_back_instead_of_misaddressing`
- [ ] `matching_anim::frames_that_match_in_size_but_address_missing_columns_are_refused`
- [ ] `matching_anim::animation_from_incidence_produces_frames`
- [x] `matching_anim::recorded_animation_reports_no_live_session`: `tests/window.rs`: another_model_ends_a_live_run
- [ ] `matching_anim::animation_starts_paused_at_frame_zero`
- [ ] `matching_anim::the_no_trace_label_stays_unreachable`
- [ ] `matching_anim::step_description_produces_readable_text`
- [ ] `matching_anim::final_frame_has_complete_matching`
- [ ] `matching_anim::the_frame_sequence_labs_cite_is_pinned`
- [ ] `matching_anim::the_tracked_column_is_decided_by_identity_not_by_substring`
- [ ] `matching_anim::a_truncated_unmatched_list_says_how_many_it_is_hiding`

### `src/matrix_marks.rs`

- [ ] `matrix_marks::a_marks_colour_is_egui_s`

### `src/matrix_panes.rs`

- [ ] `matrix_panes::the_before_pane_reads_the_before_half_of_the_report`
- [ ] `matrix_panes::the_split_labels_both_halves`
- [ ] `matrix_panes::an_unsplit_pane_draws_neither_heading`
- [ ] `matrix_panes::both_remaining_absence_branches_say_what_is_missing`
- [ ] `matrix_panes::a_missing_before_half_is_reported_rather_than_substituted`
- [ ] `matrix_panes::a_built_matrix_is_not_rebuilt_on_the_next_frame`
- [ ] `matrix_panes::a_split_spy_plot_says_why_there_is_no_before_plot`

### `src/model_list.rs`

- [ ] `model_list::the_library_window_reports_the_model_chosen`
- [ ] `model_list::the_library_window_says_when_there_is_no_survey`
- [ ] `model_list::the_open_dialog_is_polled_once_and_closed_however_it_ends`

### `src/nav_view.rs`

- [ ] `nav_view::the_crumb_names_the_specimen_then_every_level`
- [ ] `nav_view::a_nameless_specimen_still_roots_the_crumb`
- [ ] `nav_view::specimen_reports_home`
- [ ] `nav_view::back_reports_back`
- [ ] `nav_view::an_untouched_pane_asks_for_nothing`
- [ ] `nav_view::an_opening_class_is_named`
- [ ] `nav_view::a_failed_navigation_is_reported`
- [ ] `nav_view::a_navigated_class_is_not_annotated_from_the_specimen`
- [ ] `nav_view::a_navigated_node_is_not_given_the_specimens_source_line`

### `src/pointing.rs`

- [ ] `pointing::a_stage_pane_describes_its_sub_view`
- [ ] `pointing::a_secondary_click_reports_the_menu_opening_and_a_primary_click_does_not`

### `src/pre_lowering_anim.rs`

- [ ] `pre_lowering_anim::frames_walk_every_node_of_every_site_after_an_opening_frame`
- [ ] `pre_lowering_anim::seek_lands_on_the_named_node_and_refuses_a_missing_one`
- [ ] `pre_lowering_anim::an_empty_run_reports_itself`
- [ ] `pre_lowering_anim::the_empty_pane_says_what_is_absent`
- [ ] `pre_lowering_anim::the_sites_value_is_its_root_node`

### `src/question_bar.rs`

- [ ] `question_bar::a_selection_point_has_no_stage`
- [ ] `question_bar::always_summary_states_only_what_is_true`
- [ ] `question_bar::the_points_cross_clears_the_point`
- [ ] `question_bar::the_bar_shows_a_noun_and_no_verb_unless_one_was_declared`
- [ ] `question_bar::the_assembled_bar_names_both_halves_of_the_question`
- [ ] `question_bar::the_bar_does_not_resolve_this`
- [ ] `question_bar::a_question_is_trimmed_and_an_empty_one_is_not_sent`
- [ ] `question_bar::the_bar_reports_a_typed_question`
- [ ] `question_bar::drawing_the_bar_without_clicking_reports_nothing`

### `src/reduction_anim.rs`

- [ ] `reduction_anim::a_payload_with_no_search_is_not_an_animation`
- [ ] `reduction_anim::the_run_opens_before_any_record`
- [ ] `reduction_anim::an_empty_log_has_no_frames`
- [ ] `reduction_anim::an_empty_log_says_so_without_claiming_the_stage_was_skipped`
- [ ] `reduction_anim::every_frame_describes_itself`
- [ ] `reduction_anim::the_residue_comes_from_the_record_under_the_cursor`
- [ ] `reduction_anim::a_held_attempt_is_rendered_as_progress`
- [ ] `reduction_anim::an_empty_candidate_group_says_nothing_to_try`
- [ ] `reduction_anim::an_unknown_record_kind_is_named`
- [x] `reduction_anim::a_recorded_run_reports_no_live_session`: `tests/window.rs`: another_model_ends_a_live_run (one `live` field for every replay)
- [ ] `reduction_anim::the_stepper_reads_a_real_compile`

### `src/reduction_view.rs`

- [ ] `reduction_view::a_payload_with_no_search_is_not_a_view`
- [ ] `reduction_view::the_records_after_a_round_belong_to_it`
- [ ] `reduction_view::a_record_before_any_round_is_announced`
- [ ] `reduction_view::an_unknown_record_kind_is_announced`
- [ ] `reduction_view::a_record_with_no_kind_is_counted_rather_than_dropped`
- [ ] `reduction_view::an_unchanged_size_with_a_manifold_constraint_is_a_change`
- [ ] `reduction_view::an_unchanged_size_with_no_manifold_constraint_is_not_a_change`
- [ ] `reduction_view::a_refused_system_shows_no_reduced_side`
- [ ] `reduction_view::the_absence_sentences_name_what_happened`
- [ ] `reduction_view::the_raw_system_has_no_manifold_count`
- [ ] `reduction_view::the_panel_reads_a_real_compile`
- [ ] `reduction_view::a_selection_carries_its_constraint_text`
- [ ] `reduction_view::a_missing_excerpt_is_absent_rather_than_blank`
- [ ] `reduction_view::three_rounds_numbered_one_stay_three_rounds`
- [ ] `reduction_view::an_unresolved_location_is_absent_rather_than_empty`

### `src/report_sub_view.rs`

- [ ] `report_sub_view::a_singular_structural_stage_shows_the_singular_banner`
- [ ] `report_sub_view::a_non_singular_index_reduction_stage_shows_the_index_1_banner`
- [ ] `report_sub_view::a_reduced_index_reduction_stage_is_not_reported_as_a_no_op`
- [ ] `report_sub_view::a_normalized_index_reduction_stage_says_it_was_rebuilt`
- [ ] `report_sub_view::the_selection_names_exactly_what_lowering_integrates`
- [ ] `report_sub_view::the_selection_note_reaches_the_screen`
- [ ] `report_sub_view::a_non_singular_structural_stage_shows_no_banner`
- [ ] `report_sub_view::a_singular_stage_hides_blt_and_tearing_but_keeps_matching`
- [ ] `report_sub_view::clicking_a_tab_selects_that_sub_view`
- [ ] `report_sub_view::an_unavailable_tab_is_absent`
- [ ] `report_sub_view::a_stage_change_into_index_reduction_lands_on_summary`
- [ ] `report_sub_view::a_stage_change_into_a_singular_structural_stage_lands_on_summary`
- [ ] `report_sub_view::a_stage_change_into_a_healthy_structural_stage_keeps_a_view_it_still_offers`
- [ ] `report_sub_view::no_index_reduction_only_view_survives_a_move_to_structural`
- [ ] `report_sub_view::choosing_an_index_reduction_only_tab_then_moving_to_structural_leaves_a_real_tab_selected`
- [ ] `report_sub_view::redrawing_the_row_does_not_re_apply_the_default_sub_view`
- [ ] `report_sub_view::the_tabs_drawn_are_exactly_the_tabs_offered`
- [ ] `report_sub_view::a_declined_reduction_that_still_lowered_is_not_reported_as_failure`
- [ ] `report_sub_view::each_reduction_outcome_gets_its_own_banner`

### `src/screenshot.rs`

- [ ] `screenshot::a_request_follows_its_links_before_shooting`
- [ ] `screenshot::compiling_restarts_the_settle_clock`
- [ ] `screenshot::every_failure_answers_the_request`
- [ ] `screenshot::the_record_carries_the_notice_count_from_when_the_shot_began`
- [ ] `screenshot::a_stale_delivery_is_refused`
- [ ] `screenshot::the_record_names_the_links_actually_dispatched`
- [ ] `screenshot::a_pane_crop_keeps_the_pane_and_reports_itself`
- [ ] `screenshot::a_crop_that_cannot_be_made_says_window`
- [ ] `screenshot::rgba_bytes_undoes_the_premultiplication`

### `src/simplify_readable.rs`

- [ ] `simplify_readable::a_rewrite_shows_both_sides_and_links_back`
- [ ] `simplify_readable::a_simplify_that_rewrote_nothing_says_so_on_both_surfaces`

### `src/source_view.rs`

- [ ] `source_view::line_indexing_matches_str_lines`
- [ ] `source_view::block_comment_is_clipped_onto_every_line_it_covers`
- [ ] `source_view::line_tokens_tile_each_line`
- [ ] `source_view::segments_tile_the_line_and_carry_links`
- [ ] `source_view::quoted_identifier_stays_one_linked_segment`
- [ ] `source_view::out_of_range_clickable_spans_are_ignored`
- [ ] `source_view::segments_without_tokens_still_tile`
- [ ] `source_view::empty_line_produces_no_segments`
- [ ] `source_view::marks_split_runs_and_still_tile`
- [ ] `source_view::mentions_require_the_whole_path`
- [ ] `source_view::tracked_identifier_matching_is_whole_token`
- [ ] `source_view::tracked_qualified_name_matches_its_leaf`

### `src/specimen_purpose.rs`

- [ ] `specimen_purpose::a_note_is_rendered_and_the_placeholder_is_not`
- [ ] `specimen_purpose::a_missing_note_renders_the_placeholder`
- [ ] `specimen_purpose::the_purpose_placeholder_fits_the_actual_state`
- [ ] `specimen_purpose::a_real_specimens_note_is_found_where_the_pane_looks`
- [ ] `specimen_purpose::a_missing_note_is_only_looked_for_once`
- [ ] `specimen_purpose::no_model_reads_nothing`

### `src/specimen_source.rs`

- [ ] `specimen_source::a_linked_line_number_reports_its_line`

### `src/spyplot.rs`

- [ ] `spyplot::blocks_tile_the_diagonal_and_hit_test`
- [ ] `spyplot::a_structured_family_is_one_cell_per_row`
- [ ] `spyplot::empty_report_has_no_plot`
- [ ] `spyplot::caption_summarizes_structure`
- [ ] `spyplot::caption_pluralizes_coupled`
- [ ] `spyplot::caption_no_coupled_blocks`
- [ ] `spyplot::tearing_info_parsed`
- [ ] `spyplot::the_runs_tearing_is_parsed_beside_the_structural_one`
- [ ] `spyplot::a_block_with_no_readable_kind_is_reported`
- [ ] `spyplot::a_tear_variable_that_is_not_a_name_is_reported`

### `src/stage_tabs.rs`

- [ ] `stage_tabs::the_run_button_reports_a_run_and_selects_nothing`
- [ ] `stage_tabs::the_simulation_label_does_not_move_while_a_run_is_going`
- [ ] `stage_tabs::the_run_button_sits_to_the_right_of_the_simulation_label`
- [ ] `stage_tabs::a_stage_tab_selects_and_reports_a_stage_click`
- [ ] `stage_tabs::the_simulation_tab_is_reported_separately_from_a_stage`
- [ ] `stage_tabs::drawing_the_row_without_clicking_reports_nothing`
- [ ] `stage_tabs::every_compilation_stage_has_a_tab_and_the_log_does_not`
- [ ] `stage_tabs::no_compilation_stage_is_missing_from_the_tab_roster`
- [ ] `stage_tabs::a_flagged_stage_is_not_painted_as_a_failure`
- [ ] `stage_tabs::the_note_and_the_tab_agree_on_every_abnormal_outcome`

### `src/structural_readable.rs`

- [ ] `structural_readable::an_unmatched_equation_links_back`

### `src/sub_view_rows.rs`

- [ ] `sub_view_rows::each_row_appears_only_on_its_own_stage`
- [ ] `sub_view_rows::a_tree_only_stage_draws_no_row`
- [ ] `sub_view_rows::the_dae_row_needs_an_equation_sheet`
- [ ] `sub_view_rows::flatten_offers_no_tab_built_from_the_dae`
- [ ] `sub_view_rows::the_connections_tab_needs_connect_statements`
- [ ] `sub_view_rows::the_flatten_row_needs_something_beside_the_tree`
- [ ] `sub_view_rows::the_events_row_needs_its_content`
- [ ] `sub_view_rows::a_tab_click_lands_in_the_view`
- [ ] `sub_view_rows::the_default_sub_view_is_the_leftmost_tab_of_its_row`
- [ ] `sub_view_rows::a_view_the_model_no_longer_offers_is_clamped_to_the_landing_tab`
- [ ] `sub_view_rows::the_events_row_has_no_conditional_tabs`
- [ ] `sub_view_rows::the_instantiate_row_draws_only_with_a_view`
- [ ] `sub_view_rows::the_simplify_row_draws_only_with_a_view`
- [ ] `sub_view_rows::the_tree_is_available_whatever_the_compile_produced`
- [ ] `sub_view_rows::a_row_with_a_summary_tab_trades_the_selection_with_its_views`

### `src/tarjan_anim.rs`

- [ ] `tarjan_anim::equation_positions_tile_a_square_grid`
- [ ] `tarjan_anim::aiming_past_the_last_equation_is_refused`
- [ ] `tarjan_anim::tarjan_animation_from_captured_frames_produces_frames`
- [x] `tarjan_anim::recorded_animation_reports_no_live_session`: `tests/window.rs`: another_model_ends_a_live_run (one `live` field for every replay)
- [ ] `tarjan_anim::tarjan_animation_starts_paused`
- [ ] `tarjan_anim::step_description_produces_text_for_all_variants`
- [ ] `tarjan_anim::build_dep_graph_constructs_adjacency`
- [ ] `tarjan_anim::build_dep_graph_no_self_loops`
- [ ] `tarjan_anim::build_dep_graph_unmatched_var_ignored`
- [ ] `tarjan_anim::scc_membership_maps_each_node_to_the_component_that_closed_it`
- [ ] `tarjan_anim::a_component_naming_an_unplaceable_node_is_skipped`

### `src/tearing_anim.rs`

- [ ] `tearing_anim::the_run_plan_sentence_appears_only_when_the_run_replaces_the_plan`
- [ ] `tearing_anim::the_reasons_reach_the_summary`
- [ ] `tearing_anim::every_step_renders`
- [ ] `tearing_anim::an_unknown_index_degrades_rather_than_panics`
- [ ] `tearing_anim::the_capture_gets_the_step_and_both_running_sets`
- [ ] `tearing_anim::a_model_with_no_loops_is_empty`
- [ ] `tearing_anim::a_model_with_no_loops_says_so_on_screen`
- [ ] `tearing_anim::the_running_state_names_what_has_been_torn`
- [ ] `tearing_anim::a_real_algebraic_loop_is_traced_end_to_end`

### `src/tree.rs`

- [x] `tree::row_hover_appends_to_field_help_rather_than_replacing_it`: moves unchanged; it is in `src/tree_facts.rs` now
- [x] `tree::a_rendered_equation_leads_the_tooltip_and_says_whose_it_is`: moves unchanged; it is in `src/tree_facts.rs` now
- [x] `tree::nav_target_resolves_a_variable_to_its_declaring_class`: moves unchanged; it is in `src/tree_facts.rs` now
- [x] `tree::nav_target_returns_none_for_non_def_id_key`: moves unchanged; it is in `src/tree_facts.rs` now
- [x] `tree::nav_target_returns_none_for_missing_id`: moves unchanged; it is in `src/tree_facts.rs` now
- [x] `tree::nav_target_returns_none_for_non_class`: moves unchanged; it is in `src/tree_facts.rs` now
- [x] `tree::nav_target_returns_class_name`: moves unchanged; it is in `src/tree_facts.rs` now
- [x] `tree::nav_target_works_for_base_def_id`: moves unchanged; it is in `src/tree_facts.rs` now
- [x] `tree::nav_target_returns_none_for_non_numeric_value`: moves unchanged; it is in `src/tree_facts.rs` now
- [x] `tree::def_annotation_returns_none_for_non_def_key`: moves unchanged; it is in `src/tree_facts.rs` now
- [x] `tree::def_annotation_returns_label_for_class`: moves unchanged; it is in `src/tree_facts.rs` now
- [x] `tree::def_annotation_returns_label_for_definition`: moves unchanged; it is in `src/tree_facts.rs` now
- [x] `tree::collect_tracked_ancestors_finds_string_leaf`: moves unchanged; it is in `src/tree_facts.rs` now
- [x] `tree::collect_tracked_ancestors_finds_nested_match`: moves unchanged; it is in `src/tree_facts.rs` now
- [x] `tree::collect_tracked_ancestors_returns_false_when_absent`: moves unchanged; it is in `src/tree_facts.rs` now
- [x] `tree::collect_tracked_ancestors_matches_object_key`: moves unchanged; it is in `src/tree_facts.rs` now
- [x] `tree::collect_tracked_ancestors_finds_mentions_lexically`: moves unchanged; it is in `src/tree_facts.rs` now
- [x] `tree::collect_tracked_ancestors_ignores_prose_fields`: moves unchanged; it is in `src/tree_facts.rs` now
- [x] `tree::trackable_name_requires_a_real_variable`: moves unchanged; it is in `src/tree_facts.rs` now
- [x] `tree::trackable_name_offers_nothing_without_a_model`: moves unchanged; it is in `src/tree_facts.rs` now
- [x] `tree::collect_tracked_ancestors_still_matches_code_fields`: moves unchanged; it is in `src/tree_facts.rs` now
- [x] `tree::collect_tracked_ancestors_rejects_substring_in_key`: moves unchanged; it is in `src/tree_facts.rs` now
- [x] `tree::header_formats_key_and_hint`: `src/tree_facts.rs`'s rows_show_what_is_open checks the same text
- [ ] `tree::header_tracked_formats_key_and_hint`
