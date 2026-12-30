//! The tables a copy of Kotbo's settings holds, under the names the bot gives them.
//!
//! Left out on purpose: figures, journals, what the members do, and the tables that
//! hold a secret, since a copy can leave as a file.
use std::pin::Pin;

use runique::prelude::serde_json::Value;
use runique::prelude::*;
use runique::sea_orm::EntityName;

use super::rows;
use base_database::data_server::data_server_of;

/// Whose rows a server uses in a network.
#[derive(Clone, Copy)]
enum Whose {
    Own,
    /// Those of the main server, unless the server keeps this table to itself.
    Shared,
}

impl Whose {
    async fn server(self, db: &ADb, guild_id: &str, table: impl EntityName) -> String {
        match self {
            Self::Own => guild_id.to_string(),
            Self::Shared => data_server_of(db, guild_id, table).await,
        }
    }
}

type Found<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;
type Doing<'a, T> = Found<'a, Result<T, DbErr>>;

/// One table, the types of its rows put aside.
pub(super) struct Table {
    pub name: &'static str,
    /// The server whose rows `guild_id` uses.
    pub server: for<'a> fn(&'a ADb, &'a str) -> Found<'a, String>,
    pub read: for<'a> fn(&'a ADb, &'a str) -> Doing<'a, Vec<Value>>,
    /// Writes a row for the server, over the one that has its key.
    pub write: for<'a> fn(&'a ADb, &'a str, Value) -> Doing<'a, ()>,
}

/// Each table with whose rows a server uses in it, and the column a row written over
/// is found by.
macro_rules! tables {
    ($key:ident: $($name:literal $whose:ident $entities:ident::$table:ident;)*) => {
        &[$({
            use $entities::$table::{ActiveModel, Column, Entity};
            Table {
                name: $name,
                server: |db, guild_id| Box::pin(Whose::$whose.server(db, guild_id, Entity)),
                read: |db, guild_id| Box::pin(rows::read::<Entity>(db, Column::GuildId, guild_id)),
                write: |db, guild_id, row| {
                    let server = (Column::GuildId, guild_id);
                    Box::pin(rows::write::<ActiveModel>(db, server, Column::$key, row))
                },
            }
        }),*]
    };
}

/// The settings a server has once.
pub(super) static ONCE: &[Table] = tables! { GuildId:
    "AegisConfig" Shared entities_protection::aegis_config;
    "BanAppealConfig" Own entities_sanctions::ban_appeal_config;
    "AuditLoggerConfig" Own entities_measures::audit_logger_config;
    "AutoModConfig" Own entities_protection::auto_mod_config;
    "ChannelHealthConfig" Own entities_channels::channel_health_config;
    "GiveawayConfig" Own entities_community_life::giveaway_config;
    "DashboardSettings" Own entities_settings::dashboard_settings;
    "EconomyConfig" Shared entities_games::economy_config;
    "GhostAnalyzerConfig" Own entities_measures::ghost_analyzer_config;
    "WelcomeConfig" Own entities_servers::welcome_config;
    "WelcomeThreadConfig" Own entities_servers::welcome_thread_config;
    "LevelConfig" Own entities_progression::level_config;
    "CallPermissionConfig" Own entities_team::call_permission_config;
    "RaidProtectionConfig" Own entities_protection::raid_protection_config;
    "RankedConfig" Shared entities_progression::ranked_config;
    "ShopSettings" Shared entities_games::shop_settings;
    "SimulationConfig" Shared entities_team::simulation_config;
    "CommunitySite" Own entities_websites::community_site;
    "SpamDetectionConfig" Own entities_protection::spam_detection_config;
    "StarboardConfig" Own entities_progression::starboard_config;
    "TempVoiceAccessRequestConfig" Own entities_channels::temp_voice_access_request_config;
    "TempVoiceModPermissionsConfig" Own entities_channels::temp_voice_mod_permissions_config;
    "RpgTowerConfig" Own entities_games::rpg_tower_config;
    "RpgClanTowerConfig" Own entities_games::rpg_clan_tower_config;
    "ArchipelagoConfig" Own entities_games::archipelago_config;
    "TutoringConfig" Shared entities_team::tutoring_config;
    "BirthdayConfig" Own entities_community_life::birthday_config;
};

/// Those it has any number of. The parents come before their children.
pub(super) static SEVERAL: &[Table] = tables! { Id:
    "StaffHierarchy" Shared entities_team::staff_hierarchy;
    "StaffRole" Shared entities_team::staff_role;
    "StaffMember" Shared entities_team::staff_member;
    "StaffListPanel" Own entities_team::staff_list_panel;
    "StaffProcedure" Shared entities_team::staff_procedure;
    "DoingList" Shared entities_team::doing_list;
    "DoingListColumn" Shared entities_team::doing_list_column;
    "AnalyticsAlertRule" Own entities_measures::analytics_alert_rule;
    "AnalyticsReportSchedule" Own entities_measures::analytics_report_schedule;
    "AnalyticsSavedView" Own entities_measures::analytics_saved_view;
    "AnalyticsAnnotation" Own entities_measures::analytics_annotation;
    "BanAppealBlacklist" Shared entities_sanctions::ban_appeal_blacklist;
    "AutoThreadConfig" Own entities_channels::auto_thread_config;
    "ThreadPanel" Own entities_channels::thread_panel;
    "ScheduledTask" Own entities_automations::scheduled_task;
    "AutoResponse" Shared entities_automations::auto_response;
    "BannedWord" Shared entities_protection::banned_word;
    "SanctionTable" Shared entities_sanctions::sanction_table;
    "GuildLogEventConfig" Own entities_servers::guild_log_event_config;
    "GuildRegulationArticle" Shared entities_servers::guild_regulation_article;
    "GiveawayConfigPreset" Shared entities_community_life::giveaway_config_preset;
    "GiveawayTemplate" Shared entities_community_life::giveaway_template;
    "ReactionRoleMenu" Own entities_community_life::reaction_role_menu;
    "StickyMessage" Own entities_channels::sticky_message;
    "NewsCategoryConfig" Shared entities_channels::news_category_config;
    "YoutubeChannelFollow" Own entities_channels::youtube_channel_follow;
    "TwitchChannelFollow" Own entities_channels::twitch_channel_follow;
    "GithubRepoFollow" Own entities_channels::github_repo_follow;
    "HuggingFaceFollow" Own entities_channels::hugging_face_follow;
    "Feed" Own entities_channels::feed;
    "DashboardFeatureConfig" Own entities_settings::dashboard_feature_config;
    "DashboardFeatureRoleAccess" Own entities_settings::dashboard_feature_role_access;
    "DashboardRoleAccess" Own entities_settings::dashboard_role_access;
    "NotificationTarget" Own entities_settings::notification_target;
    "DashboardLayoutPreset" Own entities_settings::dashboard_layout_preset;
    "WelcomeThreadStep" Own entities_servers::welcome_thread_step;
    "WelcomeMenuPage" Own entities_servers::welcome_menu_page;
    "WelcomeExperiment" Own entities_channels::welcome_experiment;
    "LevelRoleReward" Own entities_progression::level_role_reward;
    "AutoLeaderboard" Own entities_progression::auto_leaderboard;
    "QuestDefinition" Shared entities_games::quest_definition;
    "RankedTierRole" Own entities_progression::ranked_tier_role;
    "DropConfig" Own entities_games::drop_config;
    "RecruitmentForm" Shared entities_questionnaires::recruitment_form;
    "RecruitmentPanel" Own entities_questionnaires::recruitment_panel;
    "CustomForm" Shared entities_questionnaires::custom_form;
    "TicketMacro" Shared entities_support::ticket_macro;
    "ShopOffer" Shared entities_games::shop_offer;
    "ShopPromoCode" Shared entities_games::shop_promo_code;
    "SimulationScenario" Shared entities_team::simulation_scenario;
    "TutoringItem" Shared entities_team::tutoring_item;
    "Workflow" Shared entities_automations::workflow;
    "WidgetSubscription" Own entities_settings::widget_subscription;
    "RpgItem" Shared entities_games::rpg_item;
    "RpgRecipe" Shared entities_games::rpg_recipe;
    "RpgMonster" Shared entities_games::rpg_monster;
    "RpgTitle" Shared entities_games::rpg_title;
    "RpgQuest" Shared entities_games::rpg_quest;
    "RpgRaidBoss" Shared entities_games::rpg_raid_boss;
    "RpgFish" Shared entities_games::rpg_fish;
    "RpgFishBookReward" Shared entities_games::rpg_fish_book_reward;
    "RpgDungeon" Shared entities_games::rpg_dungeon;
    "RpgAdventureEvent" Shared entities_games::rpg_adventure_event;
    "RpgTowerReward" Shared entities_games::rpg_tower_reward;
    "SitePage" Shared entities_websites::site_page;
    "SiteForumCategory" Shared entities_websites::site_forum_category;
    "SiteVoteSite" Shared entities_websites::site_vote_site;
};
