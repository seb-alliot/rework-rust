//! How the dashboard and the options of a server are set.

// `model!` looks for the tables it refers to beside its own.
use entities_servers::guild;

#[path = "custom_bot/custom_bot_config.rs"]
pub mod custom_bot_config;
#[path = "dashboard/dashboard_audit_log.rs"]
pub mod dashboard_audit_log;
#[path = "dashboard/dashboard_feature_config.rs"]
pub mod dashboard_feature_config;
#[path = "dashboard/dashboard_feature_role_access.rs"]
pub mod dashboard_feature_role_access;
#[path = "dashboard/dashboard_feature_user_access.rs"]
pub mod dashboard_feature_user_access;
#[path = "dashboard/dashboard_layout_preset.rs"]
pub mod dashboard_layout_preset;
#[path = "dashboard/dashboard_role_access.rs"]
pub mod dashboard_role_access;
#[path = "dashboard/dashboard_settings.rs"]
pub mod dashboard_settings;
#[path = "dashboard_telemetry/dashboard_telemetry_daily_stat.rs"]
pub mod dashboard_telemetry_daily_stat;
#[path = "dashboard_telemetry/dashboard_telemetry_visitor.rs"]
pub mod dashboard_telemetry_visitor;
#[path = "dashboard/dashboard_user_settings.rs"]
pub mod dashboard_user_settings;
#[path = "feature_pages/feature_page.rs"]
pub mod feature_page;
#[path = "ai/guild_ai_key.rs"]
pub mod guild_ai_key;
#[path = "ai/guild_ai_usage.rs"]
pub mod guild_ai_usage;
#[path = "dashboard/log_saved_view.rs"]
pub mod log_saved_view;
#[path = "marketplace/marketplace_listing.rs"]
pub mod marketplace_listing;
#[path = "marketplace/marketplace_transaction.rs"]
pub mod marketplace_transaction;
#[path = "mcp/mcp_api_key.rs"]
pub mod mcp_api_key;
#[path = "mcp/mcp_key_feature_access.rs"]
pub mod mcp_key_feature_access;
#[path = "dashboard/member_case_layout.rs"]
pub mod member_case_layout;
#[path = "dashboard/notification.rs"]
pub mod notification;
#[path = "dashboard/notification_dm.rs"]
pub mod notification_dm;
#[path = "dashboard/notification_preference.rs"]
pub mod notification_preference;
#[path = "dashboard/notification_target.rs"]
pub mod notification_target;
#[path = "backup/server_backup.rs"]
pub mod server_backup;
#[path = "widget/widget_subscription.rs"]
pub mod widget_subscription;
