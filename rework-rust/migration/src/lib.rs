use runique::prelude::migrations_table;
use sea_orm_migration::prelude::*;
mod m20261221_172249_create_absencestatus_enum;
mod m20261221_172249_create_acquisition_alert_states_table;
mod m20261221_172249_create_acquisition_events_table;
mod m20261221_172249_create_activation_codes_table;
mod m20261221_172249_create_admin_audit_logs_table;
mod m20261221_172249_create_admin_permission_requests_table;
mod m20261221_172249_create_adminpermissionrequeststatus_enum;
mod m20261221_172249_create_adminpermissionrequesttype_enum;
mod m20261221_172249_create_aegis_configs_table;
mod m20261221_172249_create_aegis_detections_table;
mod m20261221_172249_create_aegis_hourly_stats_table;
mod m20261221_172249_create_aegis_member_daily_stats_table;
mod m20261221_172249_create_analytics_alert_events_table;
mod m20261221_172249_create_analytics_alert_rules_table;
mod m20261221_172249_create_analytics_annotations_table;
mod m20261221_172249_create_analytics_ask_usages_table;
mod m20261221_172249_create_analytics_daily_snapshots_table;
mod m20261221_172249_create_analytics_report_schedules_table;
mod m20261221_172249_create_analytics_saved_views_table;
mod m20261221_172249_create_api_keys_table;
mod m20261221_172249_create_appealitemoutcome_enum;
mod m20261221_172249_create_audit_events_table;
mod m20261221_172249_create_audit_logger_configs_table;
mod m20261221_172249_create_authorized_instances_table;
mod m20261221_172249_create_auto_leaderboards_table;
mod m20261221_172249_create_auto_responses_table;
mod m20261221_172249_create_auto_thread_configs_table;
mod m20261221_172249_create_auto_thread_created_table;
mod m20261221_172249_create_automod_configs_table;
mod m20261221_172249_create_ban_appeal_blacklist_table;
mod m20261221_172249_create_ban_appeal_configs_table;
mod m20261221_172249_create_ban_appeal_sanctions_table;
mod m20261221_172249_create_ban_appeals_table;
mod m20261221_172249_create_ban_hygiene_records_table;
mod m20261221_172249_create_banappealstatus_enum;
mod m20261221_172249_create_banned_instances_table;
mod m20261221_172249_create_banned_words_table;
mod m20261221_172249_create_billing_consents_table;
mod m20261221_172249_create_billing_events_table;
mod m20261221_172249_create_billing_gifts_table;
mod m20261221_172249_create_billing_invoices_table;
mod m20261221_172249_create_billing_trials_table;
mod m20261221_172249_create_birthday_announcements_table;
mod m20261221_172249_create_birthday_celebrations_table;
mod m20261221_172249_create_birthday_configs_table;
mod m20261221_172249_create_birthday_gifts_table;
mod m20261221_172249_create_birthday_wishes_table;
mod m20261221_172249_create_boost_events_table;
mod m20261221_172249_create_bot_error_logs_table;
mod m20261221_172249_create_bot_global_config_table;
mod m20261221_172249_create_bot_instance_stats_table;
mod m20261221_172249_create_botactivitytype_enum;
mod m20261221_172249_create_botstatustype_enum;
mod m20261221_172249_create_broadcast_deliveries_table;
mod m20261221_172249_create_broadcast_feedbacks_table;
mod m20261221_172249_create_broadcast_logs_table;
mod m20261221_172249_create_broadcast_media_table;
mod m20261221_172249_create_broadcast_poll_votes_table;
mod m20261221_172249_create_broadcast_templates_table;
mod m20261221_172249_create_bump_states_table;
mod m20261221_172249_create_call_permission_configs_table;
mod m20261221_172249_create_callpermissionmode_enum;
mod m20261221_172249_create_callstatus_enum;
mod m20261221_172249_create_campaign_steps_table;
mod m20261221_172249_create_campaigndelivery_enum;
mod m20261221_172249_create_campaigns_table;
mod m20261221_172249_create_campaignstatus_enum;
mod m20261221_172249_create_campaignstepstatus_enum;
mod m20261221_172249_create_candidaturestatus_enum;
mod m20261221_172249_create_captcha_sessions_table;
mod m20261221_172249_create_channel_daily_stats_table;
mod m20261221_172249_create_channel_health_alerts_table;
mod m20261221_172249_create_channel_health_configs_table;
mod m20261221_172249_create_channel_link_group_daily_stats_table;
mod m20261221_172249_create_channel_link_group_members_table;
mod m20261221_172249_create_channel_link_group_messages_table;
mod m20261221_172249_create_channel_link_group_threads_table;
mod m20261221_172249_create_channel_link_groups_table;
mod m20261221_172249_create_channel_link_invites_table;
mod m20261221_172249_create_channel_link_messages_table;
mod m20261221_172249_create_channel_link_threads_table;
mod m20261221_172249_create_channel_links_table;
mod m20261221_172249_create_channel_lockdowns_table;
mod m20261221_172249_create_channel_response_daily_stats_table;
mod m20261221_172249_create_channelhealthalertstatus_enum;
mod m20261221_172249_create_channelhealthalerttype_enum;
mod m20261221_172249_create_channellinkdirection_enum;
mod m20261221_172249_create_channellinkinvitestatus_enum;
mod m20261221_172249_create_channellinkmembermode_enum;
mod m20261221_172249_create_channellinkrelaymode_enum;
mod m20261221_172249_create_clan_bet_participants_table;
mod m20261221_172249_create_clan_bet_season_awards_table;
mod m20261221_172249_create_clan_bet_sides_table;
mod m20261221_172249_create_clan_bets_table;
mod m20261221_172249_create_clan_contribution_events_table;
mod m20261221_172249_create_clan_debt_snapshots_table;
mod m20261221_172249_create_clan_member_contributions_table;
mod m20261221_172249_create_clan_point_debts_table;
mod m20261221_172249_create_clan_weekly_digests_table;
mod m20261221_172249_create_clans_table;
mod m20261221_172249_create_code_police_rules_table;
mod m20261221_172249_create_codepolicematchtype_enum;
mod m20261221_172249_create_codepolicerulecategory_enum;
mod m20261221_172249_create_codepoliceseverity_enum;
mod m20261221_172249_create_command_usage_daily_stats_table;
mod m20261221_172249_create_community_sites_table;
mod m20261221_172249_create_confessions_table;
mod m20261221_172249_create_content_item_daily_stats_table;
mod m20261221_172249_create_convocations_table;
mod m20261221_172249_create_custom_bot_configs_table;
mod m20261221_172249_create_custom_event_registrations_table;
mod m20261221_172249_create_custom_form_submissions_table;
mod m20261221_172249_create_custom_forms_table;
mod m20261221_172249_create_dashboard_audit_logs_table;
mod m20261221_172249_create_dashboard_command_usages_table;
mod m20261221_172249_create_dashboard_feature_configs_table;
mod m20261221_172249_create_dashboard_feature_role_accesses_table;
mod m20261221_172249_create_dashboard_feature_user_accesses_table;
mod m20261221_172249_create_dashboard_layout_presets_table;
mod m20261221_172249_create_dashboard_role_accesses_table;
mod m20261221_172249_create_dashboard_settings_table;
mod m20261221_172249_create_dashboard_telemetry_daily_stats_table;
mod m20261221_172249_create_dashboard_telemetry_visitors_table;
mod m20261221_172249_create_dashboard_user_settings_table;
mod m20261221_172249_create_dc_detection_samples_table;
mod m20261221_172249_create_dc_signal_weights_table;
mod m20261221_172249_create_dc_voice_sessions_table;
mod m20261221_172249_create_developer_excuses_table;
mod m20261221_172249_create_digestfrequency_enum;
mod m20261221_172249_create_discord_asset_sources_table;
mod m20261221_172249_create_discord_automod_events_table;
mod m20261221_172249_create_discord_external_guilds_table;
mod m20261221_172249_create_doing_list_columns_table;
mod m20261221_172249_create_doing_list_events_table;
mod m20261221_172249_create_doing_list_item_links_table;
mod m20261221_172249_create_doing_list_items_table;
mod m20261221_172249_create_doing_lists_table;
mod m20261221_172249_create_drop_claims_table;
mod m20261221_172249_create_drop_configs_table;
mod m20261221_172249_create_drops_table;
mod m20261221_172249_create_economy_configs_table;
mod m20261221_172249_create_emoji_ban_rules_table;
mod m20261221_172249_create_event_advent_openings_table;
mod m20261221_172249_create_event_ctf_challenges_table;
mod m20261221_172249_create_event_ctf_solves_table;
mod m20261221_172249_create_event_eggs_table;
mod m20261221_172249_create_event_participants_table;
mod m20261221_172249_create_event_quiz_questions_table;
mod m20261221_172249_create_event_quiz_responses_table;
mod m20261221_172249_create_event_tournament_matches_table;
mod m20261221_172249_create_events_table;
mod m20261221_172249_create_eventstatus_enum;
mod m20261221_172249_create_eventtype_enum;
mod m20261221_172249_create_feature_pages_table;
mod m20261221_172249_create_featured_guilds_table;
mod m20261221_172249_create_feed_items_table;
mod m20261221_172249_create_feed_subscribers_table;
mod m20261221_172249_create_feedback_messages_table;
mod m20261221_172249_create_feedbacks_table;
mod m20261221_172249_create_feeds_table;
mod m20261221_172249_create_file_filter_rules_table;
mod m20261221_172249_create_fun_counting_players_table;
mod m20261221_172249_create_fun_emoji_riddles_table;
mod m20261221_172249_create_fun_game_states_table;
mod m20261221_172249_create_ghost_analyzer_configs_table;
mod m20261221_172249_create_ghost_prune_runs_table;
mod m20261221_172249_create_github_repo_follows_table;
mod m20261221_172249_create_giveaway_config_presets_table;
mod m20261221_172249_create_giveaway_configs_table;
mod m20261221_172249_create_giveaway_templates_table;
mod m20261221_172249_create_giveaways_table;
mod m20261221_172249_create_global_admins_table;
mod m20261221_172249_create_global_blacklist_table;
mod m20261221_172249_create_guild_boost_snapshots_table;
mod m20261221_172249_create_guild_daily_stats_table;
mod m20261221_172249_create_guild_hourly_stats_table;
mod m20261221_172249_create_guild_invites_table;
mod m20261221_172249_create_guild_lifecycles_table;
mod m20261221_172249_create_guild_log_event_configs_table;
mod m20261221_172249_create_guild_network_members_table;
mod m20261221_172249_create_guild_networks_table;
mod m20261221_172249_create_guild_regulation_articles_table;
mod m20261221_172249_create_guild_word_stats_table;
mod m20261221_172249_create_guilds_table;
mod m20261221_172249_create_huggingface_follows_table;
mod m20261221_172249_create_interestdecision_enum;
mod m20261221_172249_create_invite_approval_requests_table;
mod m20261221_172249_create_itemstatus_enum;
mod m20261221_172249_create_level_configs_table;
mod m20261221_172249_create_level_role_rewards_table;
mod m20261221_172249_create_leveling_seasons_table;
mod m20261221_172249_create_linked_accounts_table;
mod m20261221_172249_create_linkedaccountstatus_enum;
mod m20261221_172249_create_linkedaccounttype_enum;
mod m20261221_172249_create_listingstatus_enum;
mod m20261221_172249_create_listingtype_enum;
mod m20261221_172249_create_local_instance_identity_table;
mod m20261221_172249_create_lotteries_table;
mod m20261221_172249_create_lottery_entries_table;
mod m20261221_172249_create_lottery_purchases_table;
mod m20261221_172249_create_lottery_winners_table;
mod m20261221_172249_create_marketplace_listings_table;
mod m20261221_172249_create_marketplace_transactions_table;
mod m20261221_172249_create_mcp_api_keys_table;
mod m20261221_172249_create_mcp_key_feature_accesses_table;
mod m20261221_172249_create_mcpkeypermission_enum;
mod m20261221_172249_create_meetingstatus_enum;
mod m20261221_172249_create_member_birthdays_table;
mod m20261221_172249_create_member_case_layouts_table;
mod m20261221_172249_create_member_daily_stats_table;
mod m20261221_172249_create_member_gain_daily_stats_table;
mod m20261221_172249_create_member_hourly_stats_table;
mod m20261221_172249_create_member_interaction_daily_stats_table;
mod m20261221_172249_create_member_invites_table;
mod m20261221_172249_create_member_jails_table;
mod m20261221_172249_create_member_levels_table;
mod m20261221_172249_create_member_profile_history_table;
mod m20261221_172249_create_member_profiles_table;
mod m20261221_172249_create_member_reports_table;
mod m20261221_172249_create_member_role_gains_table;
mod m20261221_172249_create_member_role_snapshots_table;
mod m20261221_172249_create_mentor_reports_table;
mod m20261221_172249_create_mentorreporttype_enum;
mod m20261221_172249_create_message_content_daily_stats_table;
mod m20261221_172249_create_message_logs_table;
mod m20261221_172249_create_message_reaction_daily_stats_table;
mod m20261221_172249_create_module_activation_stats_table;
mod m20261221_172249_create_module_performance_stats_table;
mod m20261221_172249_create_module_usage_stats_table;
mod m20261221_172249_create_news_articles_table;
mod m20261221_172249_create_news_category_configs_table;
mod m20261221_172249_create_notification_dms_table;
mod m20261221_172249_create_notification_preferences_table;
mod m20261221_172249_create_notification_targets_table;
mod m20261221_172249_create_notifications_table;
mod m20261221_172249_create_notificationtargettype_enum;
mod m20261221_172249_create_oralresult_enum;
mod m20261221_172249_create_outgoing_webhook_deliveries_table;
mod m20261221_172249_create_outgoing_webhooks_table;
mod m20261221_172249_create_panel_threads_table;
mod m20261221_172249_create_pollstatus_enum;
mod m20261221_172249_create_presencestatus_enum;
mod m20261221_172249_create_pulse_snapshots_table;
mod m20261221_172249_create_quest_definitions_table;
mod m20261221_172249_create_quest_progress_table;
mod m20261221_172249_create_questfrequency_enum;
mod m20261221_172249_create_questprogressstatus_enum;
mod m20261221_172249_create_questtype_enum;
mod m20261221_172249_create_raid_protection_configs_table;
mod m20261221_172249_create_rank_card_preferences_table;
mod m20261221_172249_create_rank_card_supporters_table;
mod m20261221_172249_create_ranked_configs_table;
mod m20261221_172249_create_ranked_events_table;
mod m20261221_172249_create_ranked_members_table;
mod m20261221_172249_create_ranked_rp_logs_table;
mod m20261221_172249_create_ranked_season_entries_table;
mod m20261221_172249_create_ranked_tier_roles_table;
mod m20261221_172249_create_rankedeventstatus_enum;
mod m20261221_172249_create_reaction_role_daily_stats_table;
mod m20261221_172249_create_reaction_role_menus_table;
mod m20261221_172249_create_recruitment_candidatures_table;
mod m20261221_172249_create_recruitment_forms_table;
mod m20261221_172249_create_recruitment_panels_table;
mod m20261221_172249_create_referral_codes_table;
mod m20261221_172249_create_reputation_configs_table;
mod m20261221_172249_create_reputation_tiers_table;
mod m20261221_172249_create_reputation_votes_table;
mod m20261221_172249_create_reputationvotekind_enum;
mod m20261221_172249_create_resignationstatus_enum;
mod m20261221_172249_create_rpg_adventure_events_table;
mod m20261221_172249_create_rpg_arena_matches_table;
mod m20261221_172249_create_rpg_arena_records_table;
mod m20261221_172249_create_rpg_battles_table;
mod m20261221_172249_create_rpg_black_market_offers_table;
mod m20261221_172249_create_rpg_black_market_sessions_table;
mod m20261221_172249_create_rpg_campaign_progress_table;
mod m20261221_172249_create_rpg_clan_tower_configs_table;
mod m20261221_172249_create_rpg_clan_tower_conquests_table;
mod m20261221_172249_create_rpg_clan_tower_events_table;
mod m20261221_172249_create_rpg_clan_tower_rooms_table;
mod m20261221_172249_create_rpg_drops_table;
mod m20261221_172249_create_rpg_dungeon_runs_table;
mod m20261221_172249_create_rpg_dungeons_table;
mod m20261221_172249_create_rpg_fish_catches_table;
mod m20261221_172249_create_rpg_fish_table;
mod m20261221_172249_create_rpg_fishbook_claims_table;
mod m20261221_172249_create_rpg_fishbook_rewards_table;
mod m20261221_172249_create_rpg_guild_buildings_table;
mod m20261221_172249_create_rpg_guilds_table;
mod m20261221_172249_create_rpg_inventory_items_table;
mod m20261221_172249_create_rpg_item_instances_table;
mod m20261221_172249_create_rpg_items_table;
mod m20261221_172249_create_rpg_monster_first_kills_table;
mod m20261221_172249_create_rpg_monsters_table;
mod m20261221_172249_create_rpg_profile_titles_table;
mod m20261221_172249_create_rpg_profiles_table;
mod m20261221_172249_create_rpg_quest_progress_table;
mod m20261221_172249_create_rpg_quest_team_progress_table;
mod m20261221_172249_create_rpg_quests_table;
mod m20261221_172249_create_rpg_raid_assaults_table;
mod m20261221_172249_create_rpg_raid_bonuses_table;
mod m20261221_172249_create_rpg_raid_bosses_table;
mod m20261221_172249_create_rpg_raid_teams_table;
mod m20261221_172249_create_rpg_raids_table;
mod m20261221_172249_create_rpg_recipes_table;
mod m20261221_172249_create_rpg_skill_unlocks_table;
mod m20261221_172249_create_rpg_titles_table;
mod m20261221_172249_create_rpg_tower_configs_table;
mod m20261221_172249_create_rpg_tower_profiles_table;
mod m20261221_172249_create_rpg_tower_rewards_table;
mod m20261221_172249_create_rpg_tower_runs_table;
mod m20261221_172249_create_rpgquestobjective_enum;
mod m20261221_172249_create_rpgquestscope_enum;
mod m20261221_172249_create_sanction_deletions_table;
mod m20261221_172249_create_sanction_evidence_files_table;
mod m20261221_172249_create_sanction_reports_table;
mod m20261221_172249_create_sanction_tables_table;
mod m20261221_172249_create_sanction_tiers_table;
mod m20261221_172249_create_sanctions_table;
mod m20261221_172249_create_sanctionstatus_enum;
mod m20261221_172249_create_sanctiontype_enum;
mod m20261221_172249_create_scam_domains_table;
mod m20261221_172249_create_scam_image_hashes_table;
mod m20261221_172249_create_scam_text_samples_table;
mod m20261221_172249_create_scheduled_tasks_table;
mod m20261221_172249_create_season_baselines_table;
mod m20261221_172249_create_season_snapshots_table;
mod m20261221_172249_create_seasonstatus_enum;
mod m20261221_172249_create_security_verifications_table;
mod m20261221_172249_create_server_backups_table;
mod m20261221_172249_create_shield_raid_logs_table;
mod m20261221_172249_create_shop_offers_table;
mod m20261221_172249_create_shop_orders_table;
mod m20261221_172249_create_shop_promo_codes_table;
mod m20261221_172249_create_shop_role_grants_table;
mod m20261221_172249_create_shop_settings_table;
mod m20261221_172249_create_shop_subscriptions_table;
mod m20261221_172249_create_shopofferkind_enum;
mod m20261221_172249_create_shoporderstatus_enum;
mod m20261221_172249_create_shopsubscriptionstatus_enum;
mod m20261221_172249_create_simulation_answers_table;
mod m20261221_172249_create_simulation_configs_table;
mod m20261221_172249_create_simulation_scenarios_table;
mod m20261221_172249_create_simulation_sessions_table;
mod m20261221_172249_create_site_assets_table;
mod m20261221_172249_create_site_auto_posts_table;
mod m20261221_172249_create_site_comments_table;
mod m20261221_172249_create_site_daily_stats_table;
mod m20261221_172249_create_site_forum_categories_table;
mod m20261221_172249_create_site_forum_posts_table;
mod m20261221_172249_create_site_forum_topics_table;
mod m20261221_172249_create_site_member_settings_table;
mod m20261221_172249_create_site_page_revisions_table;
mod m20261221_172249_create_site_pages_table;
mod m20261221_172249_create_site_reports_table;
mod m20261221_172249_create_site_reward_logs_table;
mod m20261221_172249_create_site_slug_redirects_table;
mod m20261221_172249_create_site_staff_profiles_table;
mod m20261221_172249_create_site_templates_table;
mod m20261221_172249_create_site_ticket_links_table;
mod m20261221_172249_create_site_visitors_table;
mod m20261221_172249_create_site_vote_sites_table;
mod m20261221_172249_create_site_votes_table;
mod m20261221_172249_create_sitecommentstatus_enum;
mod m20261221_172249_create_siteforummode_enum;
mod m20261221_172249_create_sitepagekind_enum;
mod m20261221_172249_create_sitereportstatus_enum;
mod m20261221_172249_create_siterewardkind_enum;
mod m20261221_172249_create_sitevisibility_enum;
mod m20261221_172249_create_spam_detection_configs_table;
mod m20261221_172249_create_spam_detection_samples_table;
mod m20261221_172249_create_spam_signal_weights_table;
mod m20261221_172249_create_staff_absences_table;
mod m20261221_172249_create_staff_activities_table;
mod m20261221_172249_create_staff_blacklist_table;
mod m20261221_172249_create_staff_call_invitees_table;
mod m20261221_172249_create_staff_calls_table;
mod m20261221_172249_create_staff_clearance_levels_table;
mod m20261221_172249_create_staff_evaluations_table;
mod m20261221_172249_create_staff_grade_changes_table;
mod m20261221_172249_create_staff_hierarchies_table;
mod m20261221_172249_create_staff_list_panels_table;
mod m20261221_172249_create_staff_manager_notes_table;
mod m20261221_172249_create_staff_meeting_presences_table;
mod m20261221_172249_create_staff_meetings_table;
mod m20261221_172249_create_staff_member_hierarchy_grades_table;
mod m20261221_172249_create_staff_members_table;
mod m20261221_172249_create_staff_org_canvases_table;
mod m20261221_172249_create_staff_poll_options_table;
mod m20261221_172249_create_staff_poll_votes_table;
mod m20261221_172249_create_staff_polls_table;
mod m20261221_172249_create_staff_procedure_reads_table;
mod m20261221_172249_create_staff_procedures_table;
mod m20261221_172249_create_staff_reminders_table;
mod m20261221_172249_create_staff_resignations_table;
mod m20261221_172249_create_staff_roles_table;
mod m20261221_172249_create_staff_server_links_table;
mod m20261221_172249_create_staff_server_role_mappings_table;
mod m20261221_172249_create_staff_tasks_table;
mod m20261221_172249_create_staff_voice_sessions_table;
mod m20261221_172249_create_staff_warnings_table;
mod m20261221_172249_create_staffserversyncmode_enum;
mod m20261221_172249_create_starboard_configs_table;
mod m20261221_172249_create_starboard_entries_table;
mod m20261221_172249_create_sticky_messages_table;
mod m20261221_172249_create_suggestion_configs_table;
mod m20261221_172249_create_suggestions_table;
mod m20261221_172249_create_suspended_inviters_table;
mod m20261221_172249_create_tag_automod_configs_table;
mod m20261221_172249_create_tag_automod_events_table;
mod m20261221_172249_create_tag_automod_rules_table;
mod m20261221_172249_create_tag_risk_reports_table;
mod m20261221_172249_create_tag_waves_table;
mod m20261221_172249_create_taskpriority_enum;
mod m20261221_172249_create_taskstatus_enum;
mod m20261221_172249_create_temp_voice_access_request_configs_table;
mod m20261221_172249_create_temp_voice_channels_table;
mod m20261221_172249_create_temp_voice_mod_permissions_configs_table;
mod m20261221_172249_create_testing_periods_table;
mod m20261221_172249_create_testingperiodstatus_enum;
mod m20261221_172249_create_thread_panels_table;
mod m20261221_172249_create_ticket_blacklist_table;
mod m20261221_172249_create_ticket_macros_table;
mod m20261221_172249_create_ticket_satisfactions_table;
mod m20261221_172249_create_ticket_staff_signatures_table;
mod m20261221_172249_create_ticket_web_messages_table;
mod m20261221_172249_create_tickets_table;
mod m20261221_172249_create_ticketstatus_enum;
mod m20261221_172249_create_tournament_bets_table;
mod m20261221_172249_create_tournament_entrants_table;
mod m20261221_172249_create_tournament_match_slots_table;
mod m20261221_172249_create_tournament_result_changes_table;
mod m20261221_172249_create_tournament_results_table;
mod m20261221_172249_create_tournament_team_members_table;
mod m20261221_172249_create_tournament_teams_table;
mod m20261221_172249_create_tournament_vote_ballots_table;
mod m20261221_172249_create_tournament_votes_table;
mod m20261221_172249_create_tournament_waiters_table;
mod m20261221_172249_create_tournaments_table;
mod m20261221_172249_create_transcripts_table;
mod m20261221_172249_create_tutoring_checklist_progress_table;
mod m20261221_172249_create_tutoring_configs_table;
mod m20261221_172249_create_tutoring_items_table;
mod m20261221_172249_create_tutoring_logs_table;
mod m20261221_172249_create_tutoringitemstate_enum;
mod m20261221_172249_create_twitch_channel_follows_table;
mod m20261221_172249_create_user_achievements_table;
mod m20261221_172249_create_verificationaction_enum;
mod m20261221_172249_create_verificationfallbackkind_enum;
mod m20261221_172249_create_verificationlevel_enum;
mod m20261221_172249_create_verificationmode_enum;
mod m20261221_172249_create_verificationstatus_enum;
mod m20261221_172249_create_vision_blocks_table;
mod m20261221_172249_create_vision_lists_table;
mod m20261221_172249_create_vision_reviews_table;
mod m20261221_172249_create_voice_co_presence_daily_stats_table;
mod m20261221_172249_create_welcome_configs_table;
mod m20261221_172249_create_welcome_experiment_assignments_table;
mod m20261221_172249_create_welcome_experiments_table;
mod m20261221_172249_create_welcome_menu_pages_table;
mod m20261221_172249_create_welcome_thread_configs_table;
mod m20261221_172249_create_welcome_thread_steps_table;
mod m20261221_172249_create_welcome_threads_created_table;
mod m20261221_172249_create_wellbeing_break_glass_logs_table;
mod m20261221_172249_create_wellbeing_case_attachments_table;
mod m20261221_172249_create_wellbeing_case_events_table;
mod m20261221_172249_create_wellbeing_case_notes_table;
mod m20261221_172249_create_wellbeing_case_tasks_table;
mod m20261221_172249_create_wellbeing_cases_table;
mod m20261221_172249_create_wellbeing_configs_table;
mod m20261221_172249_create_wellbeing_distress_signals_table;
mod m20261221_172249_create_wellbeing_profile_notes_table;
mod m20261221_172249_create_wellbeing_profiles_table;
mod m20261221_172249_create_wellbeing_reporter_messages_table;
mod m20261221_172249_create_whitelabel_instances_table;
mod m20261221_172249_create_widget_subscriptions_table;
mod m20261221_172249_create_workflow_cooldowns_table;
mod m20261221_172249_create_workflow_execution_steps_table;
mod m20261221_172249_create_workflow_executions_table;
mod m20261221_172249_create_workflow_kept_messages_table;
mod m20261221_172249_create_workflow_member_runs_table;
mod m20261221_172249_create_workflow_sweeps_table;
mod m20261221_172249_create_workflow_temporary_roles_table;
mod m20261221_172249_create_workflow_variables_table;
mod m20261221_172249_create_workflows_table;
mod m20261221_172249_create_wrapped_announcements_table;
mod m20261221_172249_create_wrapped_baselines_table;
mod m20261221_172249_create_wrapped_guild_settings_table;
mod m20261221_172249_create_wrapped_slide_reactions_table;
mod m20261221_172249_create_wrapped_snapshots_table;
mod m20261221_172249_create_youtube_channel_follows_table;
mod m20261221_172249_extend_eihwaz_users_table;
mod m20261223_174803_alter_staff_server_links_table;
mod m20261223_232444_alter_banned_words_table;
mod m20261224_004349_create_activity_roles_table;
mod m20261224_004349_create_aegis_topic_daily_stats_table;
mod m20261224_004349_create_archipelago_configs_table;
mod m20261224_004349_create_archipelago_purses_table;
mod m20261224_004349_create_archipelago_seas_table;
mod m20261224_004349_create_archipelago_discoveries_table;
mod m20261224_004349_create_archipelago_sailors_table;
mod m20261224_004349_create_bot_error_resolutions_table;
mod m20261224_004349_create_channel_health_archives_table;
mod m20261224_004349_create_date_polls_table;
mod m20261224_004349_create_date_poll_votes_table;
mod m20261224_004349_create_guild_channel_records_table;
mod m20261224_004349_create_linked_account_primaries_table;
mod m20261224_004349_create_log_saved_views_table;
mod m20261224_004349_create_mod_transparency_configs_table;
mod m20261224_004349_create_report_incidents_table;
mod m20261224_004349_create_report_reporter_flags_table;
mod m20261224_004349_create_staff_availabilities_table;
mod m20261224_004349_create_ticket_github_integrations_table;
mod m20261224_004349_create_ticket_kb_articles_table;
mod m20261224_004349_create_ticket_transcript_storages_table;
mod m20261224_004349_create_welcome_messages_table;
mod m20261224_004349_create_xp_boosts_table;
mod m20261224_004349_alter_aegis_configs_table;
mod m20261224_004349_alter_automod_configs_table;
mod m20261224_004349_alter_birthday_configs_table;
mod m20261224_004349_alter_bot_error_logs_table;
mod m20261224_004349_alter_captcha_sessions_table;
mod m20261224_004349_alter_custom_event_registrations_table;
mod m20261224_004349_alter_custom_form_submissions_table;
mod m20261224_004349_alter_economy_configs_table;
mod m20261224_004349_alter_guild_invites_table;
mod m20261224_004349_alter_guild_network_members_table;
mod m20261224_004349_alter_guilds_table;
mod m20261224_004349_alter_member_jails_table;
mod m20261224_004349_alter_member_reports_table;
mod m20261224_004349_alter_raid_protection_configs_table;
mod m20261224_004349_alter_recruitment_candidatures_table;
mod m20261224_004349_alter_rpg_monsters_table;
mod m20261224_004349_alter_rpg_profiles_table;
mod m20261224_004349_alter_rpg_raid_bosses_table;
mod m20261224_004349_alter_sanctions_table;
mod m20261224_004349_alter_scheduled_tasks_table;
mod m20261224_004349_alter_spam_detection_configs_table;
mod m20261224_004349_alter_staff_calls_table;
mod m20261224_004349_alter_staff_reminders_table;
mod m20261224_004349_alter_staff_tasks_table;
mod m20261224_004349_alter_sticky_messages_table;
mod m20261224_004349_alter_suggestion_configs_table;
mod m20261224_004349_alter_tickets_table;
mod m20261224_004349_alter_transcripts_table;
mod m20261224_004349_alter_welcome_configs_table;
mod m20261224_004349_alter_welcome_thread_steps_table;
mod m20261224_113323_alter_date_poll_votes_table;
mod m20261224_113323_alter_date_polls_table;
mod m20261224_231906_create_feedback_attachments_table;
mod m20261224_231906_alter_staff_poll_votes_table;
mod m20261227_211721_alter_banned_words_table;
mod m20261227_211721_alter_custom_event_registrations_table;
mod m20261227_211721_alter_guilds_table;
mod m20261227_211721_alter_member_profiles_table;
mod m20261227_211721_alter_sanctions_table;
mod m20261227_211721_alter_staff_activities_table;
mod m20261227_211721_alter_tickets_table;
mod m20261227_211721_alter_welcome_experiment_assignments_table;

pub struct Migrator;

#[async_trait::async_trait]
impl MigratorTrait for Migrator {
    fn migrations() -> Vec<Box<dyn MigrationTrait>> {
        vec![
            Box::new(migrations_table::EihwazUsersMigration),
            Box::new(migrations_table::EihwazSessionsMigration),
            Box::new(migrations_table::AdminTableMigration),
            Box::new(migrations_table::EihwazHistoryMigration),
            Box::new(migrations_table::EihwazResetTokensMigration),
            Box::new(migrations_table::EihwazIndexesMigration),
            Box::new(runique_cli::table_runique::eihwaz_migration::EihwazMigrationMigration),
            Box::new(m20261221_172249_create_absencestatus_enum::Migration),
            Box::new(m20261221_172249_create_adminpermissionrequeststatus_enum::Migration),
            Box::new(m20261221_172249_create_adminpermissionrequesttype_enum::Migration),
            Box::new(m20261221_172249_create_appealitemoutcome_enum::Migration),
            Box::new(m20261221_172249_create_banappealstatus_enum::Migration),
            Box::new(m20261221_172249_create_botactivitytype_enum::Migration),
            Box::new(m20261221_172249_create_botstatustype_enum::Migration),
            Box::new(m20261221_172249_create_callpermissionmode_enum::Migration),
            Box::new(m20261221_172249_create_callstatus_enum::Migration),
            Box::new(m20261221_172249_create_campaigndelivery_enum::Migration),
            Box::new(m20261221_172249_create_campaignstatus_enum::Migration),
            Box::new(m20261221_172249_create_campaignstepstatus_enum::Migration),
            Box::new(m20261221_172249_create_candidaturestatus_enum::Migration),
            Box::new(m20261221_172249_create_channelhealthalertstatus_enum::Migration),
            Box::new(m20261221_172249_create_channelhealthalerttype_enum::Migration),
            Box::new(m20261221_172249_create_channellinkdirection_enum::Migration),
            Box::new(m20261221_172249_create_channellinkinvitestatus_enum::Migration),
            Box::new(m20261221_172249_create_channellinkmembermode_enum::Migration),
            Box::new(m20261221_172249_create_channellinkrelaymode_enum::Migration),
            Box::new(m20261221_172249_create_codepolicematchtype_enum::Migration),
            Box::new(m20261221_172249_create_codepolicerulecategory_enum::Migration),
            Box::new(m20261221_172249_create_codepoliceseverity_enum::Migration),
            Box::new(m20261221_172249_create_digestfrequency_enum::Migration),
            Box::new(m20261221_172249_create_eventstatus_enum::Migration),
            Box::new(m20261221_172249_create_eventtype_enum::Migration),
            Box::new(m20261221_172249_create_interestdecision_enum::Migration),
            Box::new(m20261221_172249_create_itemstatus_enum::Migration),
            Box::new(m20261221_172249_create_linkedaccountstatus_enum::Migration),
            Box::new(m20261221_172249_create_linkedaccounttype_enum::Migration),
            Box::new(m20261221_172249_create_listingstatus_enum::Migration),
            Box::new(m20261221_172249_create_listingtype_enum::Migration),
            Box::new(m20261221_172249_create_mcpkeypermission_enum::Migration),
            Box::new(m20261221_172249_create_meetingstatus_enum::Migration),
            Box::new(m20261221_172249_create_mentorreporttype_enum::Migration),
            Box::new(m20261221_172249_create_notificationtargettype_enum::Migration),
            Box::new(m20261221_172249_create_oralresult_enum::Migration),
            Box::new(m20261221_172249_create_pollstatus_enum::Migration),
            Box::new(m20261221_172249_create_presencestatus_enum::Migration),
            Box::new(m20261221_172249_create_questfrequency_enum::Migration),
            Box::new(m20261221_172249_create_questprogressstatus_enum::Migration),
            Box::new(m20261221_172249_create_questtype_enum::Migration),
            Box::new(m20261221_172249_create_rankedeventstatus_enum::Migration),
            Box::new(m20261221_172249_create_reputationvotekind_enum::Migration),
            Box::new(m20261221_172249_create_resignationstatus_enum::Migration),
            Box::new(m20261221_172249_create_rpgquestobjective_enum::Migration),
            Box::new(m20261221_172249_create_rpgquestscope_enum::Migration),
            Box::new(m20261221_172249_create_sanctionstatus_enum::Migration),
            Box::new(m20261221_172249_create_sanctiontype_enum::Migration),
            Box::new(m20261221_172249_create_seasonstatus_enum::Migration),
            Box::new(m20261221_172249_create_shopofferkind_enum::Migration),
            Box::new(m20261221_172249_create_shoporderstatus_enum::Migration),
            Box::new(m20261221_172249_create_shopsubscriptionstatus_enum::Migration),
            Box::new(m20261221_172249_create_sitecommentstatus_enum::Migration),
            Box::new(m20261221_172249_create_siteforummode_enum::Migration),
            Box::new(m20261221_172249_create_sitepagekind_enum::Migration),
            Box::new(m20261221_172249_create_sitereportstatus_enum::Migration),
            Box::new(m20261221_172249_create_siterewardkind_enum::Migration),
            Box::new(m20261221_172249_create_sitevisibility_enum::Migration),
            Box::new(m20261221_172249_create_staffserversyncmode_enum::Migration),
            Box::new(m20261221_172249_create_taskpriority_enum::Migration),
            Box::new(m20261221_172249_create_taskstatus_enum::Migration),
            Box::new(m20261221_172249_create_testingperiodstatus_enum::Migration),
            Box::new(m20261221_172249_create_ticketstatus_enum::Migration),
            Box::new(m20261221_172249_create_tutoringitemstate_enum::Migration),
            Box::new(m20261221_172249_create_verificationaction_enum::Migration),
            Box::new(m20261221_172249_create_verificationfallbackkind_enum::Migration),
            Box::new(m20261221_172249_create_verificationlevel_enum::Migration),
            Box::new(m20261221_172249_create_verificationmode_enum::Migration),
            Box::new(m20261221_172249_create_verificationstatus_enum::Migration),
            Box::new(m20261221_172249_create_acquisition_alert_states_table::Migration),
            Box::new(m20261221_172249_create_acquisition_events_table::Migration),
            Box::new(m20261221_172249_create_activation_codes_table::Migration),
            Box::new(m20261221_172249_create_admin_audit_logs_table::Migration),
            Box::new(m20261221_172249_create_analytics_ask_usages_table::Migration),
            Box::new(m20261221_172249_create_analytics_daily_snapshots_table::Migration),
            Box::new(m20261221_172249_create_authorized_instances_table::Migration),
            Box::new(m20261221_172249_create_banned_instances_table::Migration),
            Box::new(m20261221_172249_create_billing_consents_table::Migration),
            Box::new(m20261221_172249_create_billing_events_table::Migration),
            Box::new(m20261221_172249_create_billing_gifts_table::Migration),
            Box::new(m20261221_172249_create_billing_invoices_table::Migration),
            Box::new(m20261221_172249_create_billing_trials_table::Migration),
            Box::new(m20261221_172249_create_boost_events_table::Migration),
            Box::new(m20261221_172249_create_bot_error_logs_table::Migration),
            Box::new(m20261221_172249_create_bot_global_config_table::Migration),
            Box::new(m20261221_172249_create_bot_instance_stats_table::Migration),
            Box::new(m20261221_172249_create_broadcast_logs_table::Migration),
            Box::new(m20261221_172249_create_broadcast_deliveries_table::Migration),
            Box::new(m20261221_172249_create_broadcast_feedbacks_table::Migration),
            Box::new(m20261221_172249_create_broadcast_media_table::Migration),
            Box::new(m20261221_172249_create_broadcast_poll_votes_table::Migration),
            Box::new(m20261221_172249_create_broadcast_templates_table::Migration),
            Box::new(m20261221_172249_create_channel_link_messages_table::Migration),
            Box::new(m20261221_172249_create_channel_link_threads_table::Migration),
            Box::new(m20261221_172249_create_dashboard_command_usages_table::Migration),
            Box::new(m20261221_172249_create_dashboard_telemetry_daily_stats_table::Migration),
            Box::new(m20261221_172249_create_dashboard_telemetry_visitors_table::Migration),
            Box::new(m20261221_172249_create_developer_excuses_table::Migration),
            Box::new(m20261221_172249_create_discord_asset_sources_table::Migration),
            Box::new(m20261221_172249_create_discord_automod_events_table::Migration),
            Box::new(m20261221_172249_create_discord_external_guilds_table::Migration),
            Box::new(m20261221_172249_create_emoji_ban_rules_table::Migration),
            Box::new(m20261221_172249_create_feature_pages_table::Migration),
            Box::new(m20261221_172249_create_featured_guilds_table::Migration),
            Box::new(m20261221_172249_create_feedbacks_table::Migration),
            Box::new(m20261221_172249_create_feedback_messages_table::Migration),
            Box::new(m20261221_172249_create_global_admins_table::Migration),
            Box::new(m20261221_172249_create_global_blacklist_table::Migration),
            Box::new(m20261221_172249_create_guild_boost_snapshots_table::Migration),
            Box::new(m20261221_172249_create_guild_lifecycles_table::Migration),
            Box::new(m20261221_172249_create_guild_networks_table::Migration),
            Box::new(m20261221_172249_create_local_instance_identity_table::Migration),
            Box::new(m20261221_172249_create_notification_dms_table::Migration),
            Box::new(m20261221_172249_create_notification_preferences_table::Migration),
            Box::new(m20261221_172249_create_rank_card_preferences_table::Migration),
            Box::new(m20261221_172249_create_rank_card_supporters_table::Migration),
            Box::new(m20261221_172249_create_referral_codes_table::Migration),
            Box::new(m20261221_172249_create_shop_offers_table::Migration),
            Box::new(m20261221_172249_create_shop_orders_table::Migration),
            Box::new(m20261221_172249_create_shop_promo_codes_table::Migration),
            Box::new(m20261221_172249_create_shop_role_grants_table::Migration),
            Box::new(m20261221_172249_create_shop_settings_table::Migration),
            Box::new(m20261221_172249_create_shop_subscriptions_table::Migration),
            Box::new(m20261221_172249_create_site_daily_stats_table::Migration),
            Box::new(m20261221_172249_create_site_member_settings_table::Migration),
            Box::new(m20261221_172249_create_site_reward_logs_table::Migration),
            Box::new(m20261221_172249_create_site_staff_profiles_table::Migration),
            Box::new(m20261221_172249_create_site_templates_table::Migration),
            Box::new(m20261221_172249_create_site_ticket_links_table::Migration),
            Box::new(m20261221_172249_create_site_visitors_table::Migration),
            Box::new(m20261221_172249_create_tag_automod_configs_table::Migration),
            Box::new(m20261221_172249_create_tag_automod_events_table::Migration),
            Box::new(m20261221_172249_create_tag_automod_rules_table::Migration),
            Box::new(m20261221_172249_create_tag_risk_reports_table::Migration),
            Box::new(m20261221_172249_create_tag_waves_table::Migration),
            Box::new(m20261221_172249_create_transcripts_table::Migration),
            Box::new(m20261221_172249_create_user_achievements_table::Migration),
            Box::new(m20261221_172249_create_whitelabel_instances_table::Migration),
            Box::new(m20261221_172249_create_guilds_table::Migration),
            Box::new(m20261221_172249_create_admin_permission_requests_table::Migration),
            Box::new(m20261221_172249_create_aegis_configs_table::Migration),
            Box::new(m20261221_172249_create_aegis_detections_table::Migration),
            Box::new(m20261221_172249_create_aegis_hourly_stats_table::Migration),
            Box::new(m20261221_172249_create_aegis_member_daily_stats_table::Migration),
            Box::new(m20261221_172249_create_analytics_alert_rules_table::Migration),
            Box::new(m20261221_172249_create_analytics_alert_events_table::Migration),
            Box::new(m20261221_172249_create_analytics_annotations_table::Migration),
            Box::new(m20261221_172249_create_analytics_report_schedules_table::Migration),
            Box::new(m20261221_172249_create_analytics_saved_views_table::Migration),
            Box::new(m20261221_172249_create_audit_events_table::Migration),
            Box::new(m20261221_172249_create_audit_logger_configs_table::Migration),
            Box::new(m20261221_172249_create_auto_leaderboards_table::Migration),
            Box::new(m20261221_172249_create_auto_responses_table::Migration),
            Box::new(m20261221_172249_create_auto_thread_configs_table::Migration),
            Box::new(m20261221_172249_create_auto_thread_created_table::Migration),
            Box::new(m20261221_172249_create_automod_configs_table::Migration),
            Box::new(m20261221_172249_create_ban_appeal_blacklist_table::Migration),
            Box::new(m20261221_172249_create_ban_appeals_table::Migration),
            Box::new(m20261221_172249_create_ban_hygiene_records_table::Migration),
            Box::new(m20261221_172249_create_banned_words_table::Migration),
            Box::new(m20261221_172249_create_birthday_announcements_table::Migration),
            Box::new(m20261221_172249_create_birthday_celebrations_table::Migration),
            Box::new(m20261221_172249_create_birthday_configs_table::Migration),
            Box::new(m20261221_172249_create_birthday_gifts_table::Migration),
            Box::new(m20261221_172249_create_birthday_wishes_table::Migration),
            Box::new(m20261221_172249_create_bump_states_table::Migration),
            Box::new(m20261221_172249_create_call_permission_configs_table::Migration),
            Box::new(m20261221_172249_create_campaigns_table::Migration),
            Box::new(m20261221_172249_create_campaign_steps_table::Migration),
            Box::new(m20261221_172249_create_captcha_sessions_table::Migration),
            Box::new(m20261221_172249_create_channel_daily_stats_table::Migration),
            Box::new(m20261221_172249_create_channel_health_alerts_table::Migration),
            Box::new(m20261221_172249_create_channel_health_configs_table::Migration),
            Box::new(m20261221_172249_create_channel_link_groups_table::Migration),
            Box::new(m20261221_172249_create_channel_link_group_daily_stats_table::Migration),
            Box::new(m20261221_172249_create_channel_link_group_members_table::Migration),
            Box::new(m20261221_172249_create_channel_link_group_messages_table::Migration),
            Box::new(m20261221_172249_create_channel_link_group_threads_table::Migration),
            Box::new(m20261221_172249_create_channel_link_invites_table::Migration),
            Box::new(m20261221_172249_create_channel_links_table::Migration),
            Box::new(m20261221_172249_create_channel_lockdowns_table::Migration),
            Box::new(m20261221_172249_create_channel_response_daily_stats_table::Migration),
            Box::new(m20261221_172249_create_clan_bet_season_awards_table::Migration),
            Box::new(m20261221_172249_create_clan_bets_table::Migration),
            Box::new(m20261221_172249_create_clan_bet_sides_table::Migration),
            Box::new(m20261221_172249_create_clan_bet_participants_table::Migration),
            Box::new(m20261221_172249_create_clan_debt_snapshots_table::Migration),
            Box::new(m20261221_172249_create_clan_point_debts_table::Migration),
            Box::new(m20261221_172249_create_clans_table::Migration),
            Box::new(m20261221_172249_create_clan_contribution_events_table::Migration),
            Box::new(m20261221_172249_create_clan_member_contributions_table::Migration),
            Box::new(m20261221_172249_create_clan_weekly_digests_table::Migration),
            Box::new(m20261221_172249_create_code_police_rules_table::Migration),
            Box::new(m20261221_172249_create_command_usage_daily_stats_table::Migration),
            Box::new(m20261221_172249_create_community_sites_table::Migration),
            Box::new(m20261221_172249_create_confessions_table::Migration),
            Box::new(m20261221_172249_create_content_item_daily_stats_table::Migration),
            Box::new(m20261221_172249_create_convocations_table::Migration),
            Box::new(m20261221_172249_create_custom_bot_configs_table::Migration),
            Box::new(m20261221_172249_create_dashboard_audit_logs_table::Migration),
            Box::new(m20261221_172249_create_dashboard_feature_configs_table::Migration),
            Box::new(m20261221_172249_create_dashboard_feature_role_accesses_table::Migration),
            Box::new(m20261221_172249_create_dashboard_feature_user_accesses_table::Migration),
            Box::new(m20261221_172249_create_dashboard_layout_presets_table::Migration),
            Box::new(m20261221_172249_create_dashboard_role_accesses_table::Migration),
            Box::new(m20261221_172249_create_dashboard_settings_table::Migration),
            Box::new(m20261221_172249_create_dashboard_user_settings_table::Migration),
            Box::new(m20261221_172249_create_dc_detection_samples_table::Migration),
            Box::new(m20261221_172249_create_dc_signal_weights_table::Migration),
            Box::new(m20261221_172249_create_dc_voice_sessions_table::Migration),
            Box::new(m20261221_172249_create_doing_lists_table::Migration),
            Box::new(m20261221_172249_create_doing_list_columns_table::Migration),
            Box::new(m20261221_172249_create_drop_configs_table::Migration),
            Box::new(m20261221_172249_create_drops_table::Migration),
            Box::new(m20261221_172249_create_drop_claims_table::Migration),
            Box::new(m20261221_172249_create_economy_configs_table::Migration),
            Box::new(m20261221_172249_create_feeds_table::Migration),
            Box::new(m20261221_172249_create_feed_items_table::Migration),
            Box::new(m20261221_172249_create_feed_subscribers_table::Migration),
            Box::new(m20261221_172249_create_file_filter_rules_table::Migration),
            Box::new(m20261221_172249_create_fun_counting_players_table::Migration),
            Box::new(m20261221_172249_create_fun_emoji_riddles_table::Migration),
            Box::new(m20261221_172249_create_fun_game_states_table::Migration),
            Box::new(m20261221_172249_create_ghost_analyzer_configs_table::Migration),
            Box::new(m20261221_172249_create_ghost_prune_runs_table::Migration),
            Box::new(m20261221_172249_create_github_repo_follows_table::Migration),
            Box::new(m20261221_172249_create_giveaway_config_presets_table::Migration),
            Box::new(m20261221_172249_create_giveaway_configs_table::Migration),
            Box::new(m20261221_172249_create_giveaway_templates_table::Migration),
            Box::new(m20261221_172249_create_giveaways_table::Migration),
            Box::new(m20261221_172249_create_guild_daily_stats_table::Migration),
            Box::new(m20261221_172249_create_guild_hourly_stats_table::Migration),
            Box::new(m20261221_172249_create_guild_invites_table::Migration),
            Box::new(m20261221_172249_create_guild_log_event_configs_table::Migration),
            Box::new(m20261221_172249_create_guild_network_members_table::Migration),
            Box::new(m20261221_172249_create_guild_regulation_articles_table::Migration),
            Box::new(m20261221_172249_create_guild_word_stats_table::Migration),
            Box::new(m20261221_172249_create_huggingface_follows_table::Migration),
            Box::new(m20261221_172249_create_invite_approval_requests_table::Migration),
            Box::new(m20261221_172249_create_level_configs_table::Migration),
            Box::new(m20261221_172249_create_level_role_rewards_table::Migration),
            Box::new(m20261221_172249_create_leveling_seasons_table::Migration),
            Box::new(m20261221_172249_create_linked_accounts_table::Migration),
            Box::new(m20261221_172249_create_lotteries_table::Migration),
            Box::new(m20261221_172249_create_lottery_entries_table::Migration),
            Box::new(m20261221_172249_create_lottery_purchases_table::Migration),
            Box::new(m20261221_172249_create_lottery_winners_table::Migration),
            Box::new(m20261221_172249_create_marketplace_listings_table::Migration),
            Box::new(m20261221_172249_create_marketplace_transactions_table::Migration),
            Box::new(m20261221_172249_create_mcp_api_keys_table::Migration),
            Box::new(m20261221_172249_create_mcp_key_feature_accesses_table::Migration),
            Box::new(m20261221_172249_create_member_birthdays_table::Migration),
            Box::new(m20261221_172249_create_member_case_layouts_table::Migration),
            Box::new(m20261221_172249_create_member_daily_stats_table::Migration),
            Box::new(m20261221_172249_create_member_gain_daily_stats_table::Migration),
            Box::new(m20261221_172249_create_member_hourly_stats_table::Migration),
            Box::new(m20261221_172249_create_member_interaction_daily_stats_table::Migration),
            Box::new(m20261221_172249_create_member_invites_table::Migration),
            Box::new(m20261221_172249_create_member_jails_table::Migration),
            Box::new(m20261221_172249_create_member_levels_table::Migration),
            Box::new(m20261221_172249_create_member_profile_history_table::Migration),
            Box::new(m20261221_172249_create_member_profiles_table::Migration),
            Box::new(m20261221_172249_create_member_reports_table::Migration),
            Box::new(m20261221_172249_create_member_role_gains_table::Migration),
            Box::new(m20261221_172249_create_member_role_snapshots_table::Migration),
            Box::new(m20261221_172249_create_message_content_daily_stats_table::Migration),
            Box::new(m20261221_172249_create_message_logs_table::Migration),
            Box::new(m20261221_172249_create_message_reaction_daily_stats_table::Migration),
            Box::new(m20261221_172249_create_module_activation_stats_table::Migration),
            Box::new(m20261221_172249_create_module_performance_stats_table::Migration),
            Box::new(m20261221_172249_create_module_usage_stats_table::Migration),
            Box::new(m20261221_172249_create_news_articles_table::Migration),
            Box::new(m20261221_172249_create_news_category_configs_table::Migration),
            Box::new(m20261221_172249_create_notification_targets_table::Migration),
            Box::new(m20261221_172249_create_notifications_table::Migration),
            Box::new(m20261221_172249_create_outgoing_webhooks_table::Migration),
            Box::new(m20261221_172249_create_outgoing_webhook_deliveries_table::Migration),
            Box::new(m20261221_172249_create_pulse_snapshots_table::Migration),
            Box::new(m20261221_172249_create_quest_definitions_table::Migration),
            Box::new(m20261221_172249_create_quest_progress_table::Migration),
            Box::new(m20261221_172249_create_raid_protection_configs_table::Migration),
            Box::new(m20261221_172249_create_ranked_configs_table::Migration),
            Box::new(m20261221_172249_create_ranked_events_table::Migration),
            Box::new(m20261221_172249_create_ranked_members_table::Migration),
            Box::new(m20261221_172249_create_ranked_rp_logs_table::Migration),
            Box::new(m20261221_172249_create_ranked_season_entries_table::Migration),
            Box::new(m20261221_172249_create_ranked_tier_roles_table::Migration),
            Box::new(m20261221_172249_create_reaction_role_daily_stats_table::Migration),
            Box::new(m20261221_172249_create_reaction_role_menus_table::Migration),
            Box::new(m20261221_172249_create_recruitment_forms_table::Migration),
            Box::new(m20261221_172249_create_recruitment_panels_table::Migration),
            Box::new(m20261221_172249_create_reputation_configs_table::Migration),
            Box::new(m20261221_172249_create_reputation_tiers_table::Migration),
            Box::new(m20261221_172249_create_reputation_votes_table::Migration),
            Box::new(m20261221_172249_create_rpg_adventure_events_table::Migration),
            Box::new(m20261221_172249_create_rpg_arena_matches_table::Migration),
            Box::new(m20261221_172249_create_rpg_arena_records_table::Migration),
            Box::new(m20261221_172249_create_rpg_black_market_sessions_table::Migration),
            Box::new(m20261221_172249_create_rpg_campaign_progress_table::Migration),
            Box::new(m20261221_172249_create_rpg_clan_tower_configs_table::Migration),
            Box::new(m20261221_172249_create_rpg_clan_tower_events_table::Migration),
            Box::new(m20261221_172249_create_rpg_clan_tower_conquests_table::Migration),
            Box::new(m20261221_172249_create_rpg_clan_tower_rooms_table::Migration),
            Box::new(m20261221_172249_create_rpg_drops_table::Migration),
            Box::new(m20261221_172249_create_rpg_fish_table::Migration),
            Box::new(m20261221_172249_create_rpg_guilds_table::Migration),
            Box::new(m20261221_172249_create_rpg_guild_buildings_table::Migration),
            Box::new(m20261221_172249_create_rpg_items_table::Migration),
            Box::new(m20261221_172249_create_rpg_black_market_offers_table::Migration),
            Box::new(m20261221_172249_create_rpg_quests_table::Migration),
            Box::new(m20261221_172249_create_rpg_quest_progress_table::Migration),
            Box::new(m20261221_172249_create_rpg_quest_team_progress_table::Migration),
            Box::new(m20261221_172249_create_rpg_raid_bosses_table::Migration),
            Box::new(m20261221_172249_create_rpg_raids_table::Migration),
            Box::new(m20261221_172249_create_rpg_raid_bonuses_table::Migration),
            Box::new(m20261221_172249_create_rpg_raid_teams_table::Migration),
            Box::new(m20261221_172249_create_rpg_raid_assaults_table::Migration),
            Box::new(m20261221_172249_create_rpg_recipes_table::Migration),
            Box::new(m20261221_172249_create_rpg_titles_table::Migration),
            Box::new(m20261221_172249_create_rpg_dungeons_table::Migration),
            Box::new(m20261221_172249_create_rpg_fishbook_rewards_table::Migration),
            Box::new(m20261221_172249_create_rpg_monsters_table::Migration),
            Box::new(m20261221_172249_create_rpg_profiles_table::Migration),
            Box::new(m20261221_172249_create_rpg_battles_table::Migration),
            Box::new(m20261221_172249_create_rpg_dungeon_runs_table::Migration),
            Box::new(m20261221_172249_create_rpg_fish_catches_table::Migration),
            Box::new(m20261221_172249_create_rpg_fishbook_claims_table::Migration),
            Box::new(m20261221_172249_create_rpg_inventory_items_table::Migration),
            Box::new(m20261221_172249_create_rpg_item_instances_table::Migration),
            Box::new(m20261221_172249_create_rpg_monster_first_kills_table::Migration),
            Box::new(m20261221_172249_create_rpg_profile_titles_table::Migration),
            Box::new(m20261221_172249_create_rpg_skill_unlocks_table::Migration),
            Box::new(m20261221_172249_create_rpg_tower_configs_table::Migration),
            Box::new(m20261221_172249_create_rpg_tower_profiles_table::Migration),
            Box::new(m20261221_172249_create_rpg_tower_rewards_table::Migration),
            Box::new(m20261221_172249_create_rpg_tower_runs_table::Migration),
            Box::new(m20261221_172249_create_sanction_deletions_table::Migration),
            Box::new(m20261221_172249_create_sanction_tables_table::Migration),
            Box::new(m20261221_172249_create_sanction_tiers_table::Migration),
            Box::new(m20261221_172249_create_sanctions_table::Migration),
            Box::new(m20261221_172249_create_ban_appeal_sanctions_table::Migration),
            Box::new(m20261221_172249_create_sanction_evidence_files_table::Migration),
            Box::new(m20261221_172249_create_sanction_reports_table::Migration),
            Box::new(m20261221_172249_create_scam_domains_table::Migration),
            Box::new(m20261221_172249_create_scam_text_samples_table::Migration),
            Box::new(m20261221_172249_create_scheduled_tasks_table::Migration),
            Box::new(m20261221_172249_create_season_baselines_table::Migration),
            Box::new(m20261221_172249_create_season_snapshots_table::Migration),
            Box::new(m20261221_172249_create_security_verifications_table::Migration),
            Box::new(m20261221_172249_create_server_backups_table::Migration),
            Box::new(m20261221_172249_create_shield_raid_logs_table::Migration),
            Box::new(m20261221_172249_create_simulation_configs_table::Migration),
            Box::new(m20261221_172249_create_simulation_scenarios_table::Migration),
            Box::new(m20261221_172249_create_simulation_sessions_table::Migration),
            Box::new(m20261221_172249_create_simulation_answers_table::Migration),
            Box::new(m20261221_172249_create_site_assets_table::Migration),
            Box::new(m20261221_172249_create_site_forum_categories_table::Migration),
            Box::new(m20261221_172249_create_site_forum_topics_table::Migration),
            Box::new(m20261221_172249_create_site_forum_posts_table::Migration),
            Box::new(m20261221_172249_create_site_pages_table::Migration),
            Box::new(m20261221_172249_create_site_auto_posts_table::Migration),
            Box::new(m20261221_172249_create_site_comments_table::Migration),
            Box::new(m20261221_172249_create_site_page_revisions_table::Migration),
            Box::new(m20261221_172249_create_site_reports_table::Migration),
            Box::new(m20261221_172249_create_site_slug_redirects_table::Migration),
            Box::new(m20261221_172249_create_site_vote_sites_table::Migration),
            Box::new(m20261221_172249_create_site_votes_table::Migration),
            Box::new(m20261221_172249_create_spam_detection_configs_table::Migration),
            Box::new(m20261221_172249_create_spam_detection_samples_table::Migration),
            Box::new(m20261221_172249_create_spam_signal_weights_table::Migration),
            Box::new(m20261221_172249_create_staff_clearance_levels_table::Migration),
            Box::new(m20261221_172249_create_staff_evaluations_table::Migration),
            Box::new(m20261221_172249_create_staff_grade_changes_table::Migration),
            Box::new(m20261221_172249_create_staff_hierarchies_table::Migration),
            Box::new(m20261221_172249_create_custom_forms_table::Migration),
            Box::new(m20261221_172249_create_ban_appeal_configs_table::Migration),
            Box::new(m20261221_172249_create_custom_form_submissions_table::Migration),
            Box::new(m20261221_172249_create_events_table::Migration),
            Box::new(m20261221_172249_create_custom_event_registrations_table::Migration),
            Box::new(m20261221_172249_create_event_advent_openings_table::Migration),
            Box::new(m20261221_172249_create_event_ctf_challenges_table::Migration),
            Box::new(m20261221_172249_create_event_eggs_table::Migration),
            Box::new(m20261221_172249_create_event_participants_table::Migration),
            Box::new(m20261221_172249_create_event_ctf_solves_table::Migration),
            Box::new(m20261221_172249_create_event_quiz_questions_table::Migration),
            Box::new(m20261221_172249_create_event_quiz_responses_table::Migration),
            Box::new(m20261221_172249_create_event_tournament_matches_table::Migration),
            Box::new(m20261221_172249_create_recruitment_candidatures_table::Migration),
            Box::new(m20261221_172249_create_staff_list_panels_table::Migration),
            Box::new(m20261221_172249_create_staff_meetings_table::Migration),
            Box::new(m20261221_172249_create_staff_members_table::Migration),
            Box::new(m20261221_172249_create_api_keys_table::Migration),
            Box::new(m20261221_172249_create_staff_absences_table::Migration),
            Box::new(m20261221_172249_create_staff_activities_table::Migration),
            Box::new(m20261221_172249_create_staff_blacklist_table::Migration),
            Box::new(m20261221_172249_create_staff_calls_table::Migration),
            Box::new(m20261221_172249_create_staff_call_invitees_table::Migration),
            Box::new(m20261221_172249_create_staff_manager_notes_table::Migration),
            Box::new(m20261221_172249_create_staff_meeting_presences_table::Migration),
            Box::new(m20261221_172249_create_staff_member_hierarchy_grades_table::Migration),
            Box::new(m20261221_172249_create_staff_org_canvases_table::Migration),
            Box::new(m20261221_172249_create_staff_polls_table::Migration),
            Box::new(m20261221_172249_create_staff_poll_options_table::Migration),
            Box::new(m20261221_172249_create_staff_poll_votes_table::Migration),
            Box::new(m20261221_172249_create_staff_procedures_table::Migration),
            Box::new(m20261221_172249_create_staff_procedure_reads_table::Migration),
            Box::new(m20261221_172249_create_staff_resignations_table::Migration),
            Box::new(m20261221_172249_create_staff_roles_table::Migration),
            Box::new(m20261221_172249_create_staff_server_links_table::Migration),
            Box::new(m20261221_172249_create_staff_server_role_mappings_table::Migration),
            Box::new(m20261221_172249_create_staff_tasks_table::Migration),
            Box::new(m20261221_172249_create_doing_list_items_table::Migration),
            Box::new(m20261221_172249_create_doing_list_events_table::Migration),
            Box::new(m20261221_172249_create_doing_list_item_links_table::Migration),
            Box::new(m20261221_172249_create_staff_reminders_table::Migration),
            Box::new(m20261221_172249_create_staff_voice_sessions_table::Migration),
            Box::new(m20261221_172249_create_staff_warnings_table::Migration),
            Box::new(m20261221_172249_create_starboard_configs_table::Migration),
            Box::new(m20261221_172249_create_starboard_entries_table::Migration),
            Box::new(m20261221_172249_create_sticky_messages_table::Migration),
            Box::new(m20261221_172249_create_suggestion_configs_table::Migration),
            Box::new(m20261221_172249_create_suggestions_table::Migration),
            Box::new(m20261221_172249_create_suspended_inviters_table::Migration),
            Box::new(m20261221_172249_create_temp_voice_access_request_configs_table::Migration),
            Box::new(m20261221_172249_create_temp_voice_channels_table::Migration),
            Box::new(m20261221_172249_create_temp_voice_mod_permissions_configs_table::Migration),
            Box::new(m20261221_172249_create_testing_periods_table::Migration),
            Box::new(m20261221_172249_create_mentor_reports_table::Migration),
            Box::new(m20261221_172249_create_thread_panels_table::Migration),
            Box::new(m20261221_172249_create_panel_threads_table::Migration),
            Box::new(m20261221_172249_create_ticket_blacklist_table::Migration),
            Box::new(m20261221_172249_create_ticket_macros_table::Migration),
            Box::new(m20261221_172249_create_ticket_satisfactions_table::Migration),
            Box::new(m20261221_172249_create_ticket_staff_signatures_table::Migration),
            Box::new(m20261221_172249_create_tickets_table::Migration),
            Box::new(m20261221_172249_create_ticket_web_messages_table::Migration),
            Box::new(m20261221_172249_create_tournaments_table::Migration),
            Box::new(m20261221_172249_create_tournament_bets_table::Migration),
            Box::new(m20261221_172249_create_tournament_entrants_table::Migration),
            Box::new(m20261221_172249_create_tournament_match_slots_table::Migration),
            Box::new(m20261221_172249_create_tournament_result_changes_table::Migration),
            Box::new(m20261221_172249_create_tournament_results_table::Migration),
            Box::new(m20261221_172249_create_tournament_votes_table::Migration),
            Box::new(m20261221_172249_create_tournament_vote_ballots_table::Migration),
            Box::new(m20261221_172249_create_tournament_waiters_table::Migration),
            Box::new(m20261221_172249_create_tournament_teams_table::Migration),
            Box::new(m20261221_172249_create_tournament_team_members_table::Migration),
            Box::new(m20261221_172249_create_tutoring_configs_table::Migration),
            Box::new(m20261221_172249_create_tutoring_items_table::Migration),
            Box::new(m20261221_172249_create_tutoring_checklist_progress_table::Migration),
            Box::new(m20261221_172249_create_tutoring_logs_table::Migration),
            Box::new(m20261221_172249_create_twitch_channel_follows_table::Migration),
            Box::new(m20261221_172249_create_vision_blocks_table::Migration),
            Box::new(m20261221_172249_create_vision_lists_table::Migration),
            Box::new(m20261221_172249_create_scam_image_hashes_table::Migration),
            Box::new(m20261221_172249_create_vision_reviews_table::Migration),
            Box::new(m20261221_172249_create_voice_co_presence_daily_stats_table::Migration),
            Box::new(m20261221_172249_create_welcome_configs_table::Migration),
            Box::new(m20261221_172249_create_welcome_experiments_table::Migration),
            Box::new(m20261221_172249_create_welcome_experiment_assignments_table::Migration),
            Box::new(m20261221_172249_create_welcome_thread_configs_table::Migration),
            Box::new(m20261221_172249_create_welcome_menu_pages_table::Migration),
            Box::new(m20261221_172249_create_welcome_thread_steps_table::Migration),
            Box::new(m20261221_172249_create_welcome_threads_created_table::Migration),
            Box::new(m20261221_172249_create_wellbeing_break_glass_logs_table::Migration),
            Box::new(m20261221_172249_create_wellbeing_cases_table::Migration),
            Box::new(m20261221_172249_create_wellbeing_case_attachments_table::Migration),
            Box::new(m20261221_172249_create_wellbeing_case_events_table::Migration),
            Box::new(m20261221_172249_create_wellbeing_case_notes_table::Migration),
            Box::new(m20261221_172249_create_wellbeing_case_tasks_table::Migration),
            Box::new(m20261221_172249_create_wellbeing_configs_table::Migration),
            Box::new(m20261221_172249_create_wellbeing_distress_signals_table::Migration),
            Box::new(m20261221_172249_create_wellbeing_profiles_table::Migration),
            Box::new(m20261221_172249_create_wellbeing_profile_notes_table::Migration),
            Box::new(m20261221_172249_create_wellbeing_reporter_messages_table::Migration),
            Box::new(m20261221_172249_create_widget_subscriptions_table::Migration),
            Box::new(m20261221_172249_create_workflow_temporary_roles_table::Migration),
            Box::new(m20261221_172249_create_workflow_variables_table::Migration),
            Box::new(m20261221_172249_create_workflows_table::Migration),
            Box::new(m20261221_172249_create_workflow_cooldowns_table::Migration),
            Box::new(m20261221_172249_create_workflow_executions_table::Migration),
            Box::new(m20261221_172249_create_workflow_execution_steps_table::Migration),
            Box::new(m20261221_172249_create_workflow_kept_messages_table::Migration),
            Box::new(m20261221_172249_create_workflow_member_runs_table::Migration),
            Box::new(m20261221_172249_create_workflow_sweeps_table::Migration),
            Box::new(m20261221_172249_create_wrapped_announcements_table::Migration),
            Box::new(m20261221_172249_create_wrapped_baselines_table::Migration),
            Box::new(m20261221_172249_create_wrapped_guild_settings_table::Migration),
            Box::new(m20261221_172249_create_wrapped_slide_reactions_table::Migration),
            Box::new(m20261221_172249_create_wrapped_snapshots_table::Migration),
            Box::new(m20261221_172249_create_youtube_channel_follows_table::Migration),
            Box::new(m20261221_172249_extend_eihwaz_users_table::Migration),
            Box::new(m20261223_174803_alter_staff_server_links_table::Migration),
            Box::new(m20261223_232444_alter_banned_words_table::Migration),
            Box::new(m20261224_004349_create_activity_roles_table::Migration),
            Box::new(m20261224_004349_create_aegis_topic_daily_stats_table::Migration),
            Box::new(m20261224_004349_create_archipelago_configs_table::Migration),
            Box::new(m20261224_004349_create_archipelago_purses_table::Migration),
            Box::new(m20261224_004349_create_archipelago_seas_table::Migration),
            Box::new(m20261224_004349_create_archipelago_discoveries_table::Migration),
            Box::new(m20261224_004349_create_archipelago_sailors_table::Migration),
            Box::new(m20261224_004349_create_bot_error_resolutions_table::Migration),
            Box::new(m20261224_004349_create_channel_health_archives_table::Migration),
            Box::new(m20261224_004349_create_date_polls_table::Migration),
            Box::new(m20261224_004349_create_date_poll_votes_table::Migration),
            Box::new(m20261224_004349_create_guild_channel_records_table::Migration),
            Box::new(m20261224_004349_create_linked_account_primaries_table::Migration),
            Box::new(m20261224_004349_create_log_saved_views_table::Migration),
            Box::new(m20261224_004349_create_mod_transparency_configs_table::Migration),
            Box::new(m20261224_004349_create_report_incidents_table::Migration),
            Box::new(m20261224_004349_create_report_reporter_flags_table::Migration),
            Box::new(m20261224_004349_create_staff_availabilities_table::Migration),
            Box::new(m20261224_004349_create_ticket_github_integrations_table::Migration),
            Box::new(m20261224_004349_create_ticket_kb_articles_table::Migration),
            Box::new(m20261224_004349_create_ticket_transcript_storages_table::Migration),
            Box::new(m20261224_004349_create_welcome_messages_table::Migration),
            Box::new(m20261224_004349_create_xp_boosts_table::Migration),
            Box::new(m20261224_004349_alter_aegis_configs_table::Migration),
            Box::new(m20261224_004349_alter_automod_configs_table::Migration),
            Box::new(m20261224_004349_alter_birthday_configs_table::Migration),
            Box::new(m20261224_004349_alter_bot_error_logs_table::Migration),
            Box::new(m20261224_004349_alter_captcha_sessions_table::Migration),
            Box::new(m20261224_004349_alter_custom_event_registrations_table::Migration),
            Box::new(m20261224_004349_alter_custom_form_submissions_table::Migration),
            Box::new(m20261224_004349_alter_economy_configs_table::Migration),
            Box::new(m20261224_004349_alter_guild_invites_table::Migration),
            Box::new(m20261224_004349_alter_guild_network_members_table::Migration),
            Box::new(m20261224_004349_alter_guilds_table::Migration),
            Box::new(m20261224_004349_alter_member_jails_table::Migration),
            Box::new(m20261224_004349_alter_member_reports_table::Migration),
            Box::new(m20261224_004349_alter_raid_protection_configs_table::Migration),
            Box::new(m20261224_004349_alter_recruitment_candidatures_table::Migration),
            Box::new(m20261224_004349_alter_rpg_monsters_table::Migration),
            Box::new(m20261224_004349_alter_rpg_profiles_table::Migration),
            Box::new(m20261224_004349_alter_rpg_raid_bosses_table::Migration),
            Box::new(m20261224_004349_alter_sanctions_table::Migration),
            Box::new(m20261224_004349_alter_scheduled_tasks_table::Migration),
            Box::new(m20261224_004349_alter_spam_detection_configs_table::Migration),
            Box::new(m20261224_004349_alter_staff_calls_table::Migration),
            Box::new(m20261224_004349_alter_staff_reminders_table::Migration),
            Box::new(m20261224_004349_alter_staff_tasks_table::Migration),
            Box::new(m20261224_004349_alter_sticky_messages_table::Migration),
            Box::new(m20261224_004349_alter_suggestion_configs_table::Migration),
            Box::new(m20261224_004349_alter_tickets_table::Migration),
            Box::new(m20261224_004349_alter_transcripts_table::Migration),
            Box::new(m20261224_004349_alter_welcome_configs_table::Migration),
            Box::new(m20261224_004349_alter_welcome_thread_steps_table::Migration),
            Box::new(m20261224_113323_alter_date_poll_votes_table::Migration),
            Box::new(m20261224_113323_alter_date_polls_table::Migration),
            Box::new(m20261224_231906_create_feedback_attachments_table::Migration),
            Box::new(m20261224_231906_alter_staff_poll_votes_table::Migration),
            Box::new(m20261227_211721_alter_banned_words_table::Migration),
            Box::new(m20261227_211721_alter_custom_event_registrations_table::Migration),
            Box::new(m20261227_211721_alter_guilds_table::Migration),
            Box::new(m20261227_211721_alter_member_profiles_table::Migration),
            Box::new(m20261227_211721_alter_sanctions_table::Migration),
            Box::new(m20261227_211721_alter_staff_activities_table::Migration),
            Box::new(m20261227_211721_alter_tickets_table::Migration),
            Box::new(m20261227_211721_alter_welcome_experiment_assignments_table::Migration),
        ]
    }
}
