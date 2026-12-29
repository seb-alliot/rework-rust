//! What the state reads of a server's row, without its two hundred other columns.
use runique::prelude::{serde_json::Value, *};
use runique::sea_orm::DerivePartialModel;

use entities_servers::guild;
use guild_core::modules::states::ServerModules;

#[derive(DerivePartialModel)]
#[sea_orm(entity = "guild::Entity")]
pub struct ServerRow {
    #[sea_orm(nested)]
    pub modules: ServerModules,
    pub updated_at: NaiveDateTime,

    pub stripe_subscription_id: Option<String>,
    pub stripe_subscription_status: Option<String>,
    pub stripe_current_period_end: Option<NaiveDateTime>,
    pub access_type: String,
    pub activation_code: Option<String>,

    pub config_channel_id: Option<String>,
    pub log_channel_id: Option<String>,
    pub log_ignored_channel_ids: Option<Vec<String>>,
    pub regulation_channel_id: Option<String>,
    pub regulation_message_id: Option<String>,
    pub regulation_role_id: Option<String>,
    pub meeting_announcement_channel_id: Option<String>,
    pub meeting_voice_channel_id: Option<String>,
    pub public_channel_id: Option<String>,
    pub news_channel_id: Option<String>,
    pub digest_channel_id: Option<String>,
    pub base_staff_role_id: Option<String>,
    pub test_staff_role_id: Option<String>,
    pub moderator_role_id: Option<String>,
    pub sanction_alert_channel_id: Option<String>,
    pub recruitment_category_id: Option<String>,
    pub recruitment_log_channel_id: Option<String>,
    pub recruitment_auto_reject: Option<Value>,
    pub status_check_channel_id: Option<String>,
    pub ticket_satisfaction_log_channel_id: Option<String>,

    pub fun_counting_channel_id: Option<String>,
    pub fun_one_word_story_channel_id: Option<String>,
    pub fun_guess_number_channel_id: Option<String>,
    pub fun_word_chain_channel_id: Option<String>,
    pub fun_emoji_riddle_channel_id: Option<String>,
    pub fun_never_say_channel_id: Option<String>,
    pub fun_emoji_only_channel_id: Option<String>,
    pub fun_image_of_day_channel_id: Option<String>,
    pub fun_confession_channel_id: Option<String>,
    pub fun_confession_log_channel_id: Option<String>,

    pub regulation_verification_enabled: bool,
    pub regulation_lock_enabled: bool,
    pub propagate_sanctions: bool,
    pub cross_server_sanctions_enabled: bool,
    pub sanction_report_skip_bots: bool,
    pub github_releases_enabled: bool,
    pub auto_thread_channels: Option<Vec<String>>,
    pub auto_thread_bots_enabled: bool,
    pub fun_punitive_mode: bool,
}

impl AsRef<ServerModules> for ServerRow {
    fn as_ref(&self) -> &ServerModules {
        &self.modules
    }
}
