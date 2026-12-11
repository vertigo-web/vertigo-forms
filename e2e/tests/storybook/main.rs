//! The vertigo-forms storybook, story by story. Every test gets a fresh page, and the stories
//! keep their state in the page only, so the tests can run in parallel.

mod chunked_upload;
mod drag_groups;
mod drop_image_file;
mod form;
mod input;
mod login;
mod modal;
mod multi_drop_down;
mod multi_select;
mod pagination;
mod photo_popup;
mod popup;
mod resource_table;
mod scroll_to_top;
mod search_panel;
mod select;
mod select_search;
mod shell;
mod spinner;
mod submit;
mod suggest;
mod switch;
mod tabs;
mod tooltip;
mod with_loader;
mod with_stable_loader;

use vertigo_forms_e2e::{browser_tests, prelude::*};

fn main() {
    let tests = browser_tests![
        shell::every_story_opens_from_its_path,
        shell::server_renders_the_story_of_the_path,
        shell::tabs_switch_stories_in_app,
        shell::back_and_forward_follow_history,
        shell::unknown_path_shows_first_story,
        shell::stories_hydrate_without_mismatches,
        input::input_sets_value_as_typed,
        input::input_with_button_sets_value_on_ok,
        input::list_input_splits_on_commas,
        popup::switch_shows_and_hides_popup,
        popup::hover_shows_popup,
        tooltip::hover_shows_hint_and_leaving_hides_it,
        tooltip::tap_shows_hint_and_tap_elsewhere_hides_it,
        tooltip::tab_shows_hint_and_escape_hides_it,
        tooltip::hint_keeps_within_the_window,
        tooltip::a_button_keeps_its_click_and_shows_its_hint_on_hover,
        modal::button_opens_window_named_by_its_title,
        modal::click_beside_or_close_button_closes,
        modal::press_in_window_let_go_beside_stays_open,
        modal::escape_closes_the_window_on_top,
        modal::tab_stays_in_the_window,
        modal::content_is_new_each_time,
        modal::title_changes_while_open,
        modal::long_content_scrolls_in_the_window,
        scroll_to_top::hidden_at_the_top_and_shown_once_scrolled,
        scroll_to_top::click_goes_back_to_the_top_smoothly,
        scroll_to_top::less_motion_jumps_to_the_top,
        scroll_to_top::shown_after_a_reload_halfway_down,
        pagination::numbers_around_the_current_page,
        pagination::first_and_last_page_without_a_way_further,
        pagination::position_without_numbers,
        pagination::a_single_page_shows_nothing,
        pagination::a_page_past_the_last_leads_back_to_it,
        photo_popup::thumbnail_opens_its_photo,
        photo_popup::buttons_and_arrow_keys_go_around,
        photo_popup::click_beside_photo_closes,
        photo_popup::swipe_goes_through_photos,
        photo_popup::tab_stays_in_the_popup,
        photo_popup::single_photo_has_no_browsing,
        photo_popup::escape_closes_the_photo_over_a_modal_not_the_modal,
        photo_popup::thumbnails_link_to_photos,
        switch::switches_share_the_value,
        select::choosing_option_sets_value,
        multi_select::buttons_toggle_values,
        multi_select::filter_click_selects_one_ctrl_click_adds,
        multi_drop_down::drop_down_toggles_values,
        drag_groups::mouse_drags_item_to_another_group,
        drag_groups::dragged_item_follows_the_pointer,
        drag_groups::finger_drags_item_to_another_group,
        drag_groups::click_picks_and_here_puts,
        drag_groups::picked_item_can_still_be_dragged,
        drag_groups::second_click_or_escape_puts_down,
        drag_groups::keyboard_picks_and_puts,
        drag_groups::escape_on_here_gives_the_focus_back,
        drag_groups::aside_shows_over_the_item_and_does_not_pick_it,
        drag_groups::aside_click_leaves_the_picked_item_where_it_is,
        drag_groups::aside_shows_with_the_keyboard_on_the_item,
        drag_groups::aside_hides_once_the_mouse_leaves,
        drag_groups::tap_on_hidden_aside_picks_the_item,
        drag_groups::focus_stays_with_the_item_its_aside_moves,
        drag_groups::focus_below_the_items_stays_as_they_change,
        drag_groups::escape_on_the_aside_is_left_to_the_page,
        drag_groups::stretched_item_fills_its_box,
        select_search::typing_filters_and_click_selects,
        select_search::arrows_and_enter_select,
        select_search::leaving_field_closes_options,
        search_panel::shows_result_for_query,
        suggest::typing_shows_suggestions_and_a_click_picks,
        suggest::arrows_highlight_and_enter_picks,
        suggest::enter_without_a_highlight_goes_to_the_app,
        suggest::escape_and_leaving_close_the_list,
        suggest::chosen_ones_are_gone_from_the_list,
        suggest::enter_done_by_the_app_closes_the_list,
        suggest::a_new_answer_keeps_the_highlight_on_its_suggestion,
        suggest::a_press_on_the_list_keeps_the_focus_in_the_field,
        suggest::arrows_keep_the_highlighted_suggestion_in_view,
        suggest::text_typed_before_the_app_started_is_cleared_by_it,
        suggest::only_the_main_button_picks,
        suggest::the_server_renders_a_plain_field,
        suggest::a_field_taken_away_asks_nothing,
        submit::fields_go_as_json_and_the_page_stays,
        submit::button_is_disabled_while_sending,
        submit::second_submit_while_sending_is_ignored,
        submit::select_all_checks_all_and_then_none,
        submit::browser_posts_the_form_without_the_app,
        submit::failure_shows_message_and_keeps_the_text,
        submit::what_the_visitor_did_before_the_app_started_is_sent,
        chunked_upload::file_goes_in_parts_and_the_page_stays,
        chunked_upload::second_submit_while_sending_is_ignored,
        chunked_upload::form_without_a_file_goes_once,
        chunked_upload::a_part_cut_off_goes_again,
        chunked_upload::a_part_finding_the_server_busy_goes_again,
        chunked_upload::a_part_nothing_moves_in_goes_again,
        chunked_upload::a_part_after_a_gap_goes_on_from_where_the_server_is,
        chunked_upload::a_file_gone_from_the_server_says_so,
        chunked_upload::the_last_part_finding_no_file_when_sent_again_is_unanswered,
        chunked_upload::the_last_part_answered_late_is_not_sent_again,
        chunked_upload::a_file_refused_says_so,
        chunked_upload::leaving_the_story_ends_the_upload,
        chunked_upload::browser_posts_the_whole_file_without_the_app,
        form::form_1_submits_changes,
        form::form_1_submits_on_enter,
        form::form_2_submits_selects,
        form::form_2_submits_chosen_photo,
        form::form_2_reverts_photo_without_submitting,
        form::tabbed_form_keeps_values_across_tabs,
        form::tabbed_form_submits_fields_of_all_tabs,
        resource_table::tables_show_their_items,
        resource_table::edit_saves_item,
        resource_table::cancel_drops_changes,
        resource_table::empty_name_is_rejected,
        resource_table::add_appends_items,
        resource_table::add_rejects_empty_name_and_cancel_closes,
        resource_table::delete_asks_first,
        resource_table::rows_keep_their_own_forms,
        resource_table::data_section_form_edits_all_fields,
        resource_table::data_section_cancel_drops_changes,
        resource_table::data_section_add_appends_items,
        resource_table::data_section_rejects_empty_name,
        resource_table::data_section_delete,
        resource_table::rejected_save_returns_to_form,
        resource_table::cancel_after_rejected_save,
        resource_table::rejected_delete_brings_row_back,
        resource_table::rejected_add_returns_to_form,
        resource_table::data_section_rejected_save_keeps_fields,
        tabs::header_switches_tabs,
        tabs::sub_views_show_their_tab,
        drop_image_file::shows_original_picture,
        drop_image_file::chosen_file_replaces_picture_until_reverted,
        drop_image_file::dropped_file_replaces_picture,
        login::wrong_password_shows_error,
        login::right_password_logs_in,
        login::enter_logs_in,
        login::custom_form_logs_in,
        spinner::spinner_is_animated,
        with_loader::follows_resource,
        with_stable_loader::both_follow_resource_until_ready,
        with_stable_loader::stable_loader_keeps_typed_text,
    ];
    // A test of a known, not yet fixed bug goes to
    // `tests.extend(known_failures(browser_tests![...]))` (see README).

    run_suite("storybook", tests);
}
