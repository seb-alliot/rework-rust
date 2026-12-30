//! `GET /giveaways/config`: who runs the draws of a server, who may enter
//! them and how they look.
use std::borrow::Cow;

use runique::prelude::Serialize;
use runique::prelude::serde_json::{Map, Value, json};
use runique::{prelude::*, translation::Lang};

use super::{
    Doing,
    appearance::{self, ListedExtraChance, WrittenByBot},
    enter,
};
use base_redis::server_language;
use base_web::response::Failure;
use entities_community_life::giveaway_config::{Entity, Model};
use guild_core::access::InGuild;

/// The columns of the appearance under the names the dashboard knows. An
/// empty text is the usual one of the server's language.
fn appearance_of(settings: &Model) -> Value {
    json!({
        "embedColorActive": settings.embed_color_active,
        "embedColorPending": settings.embed_color_pending,
        "embedColorEnded": settings.embed_color_ended,
        "embedColorValidated": settings.embed_color_validated,
        "titleTemplate": settings.title_template,
        "descriptionTemplate": settings.description_template,
        "footerTemplate": settings.footer_template,
        "thumbnailUrl": settings.thumbnail_url,
        "imageUrl": settings.image_url,
        "joinButtonLabel": settings.join_button_label,
        "joinButtonEmoji": settings.join_button_emoji,
        "joinButtonStyle": settings.join_button_style,
        "announceWinnersTemplate": settings.announce_winners_template,
        "announceNoWinnerTemplate": settings.announce_no_winner_template,
        "joinReplyTemplate": settings.join_reply_template,
        "leaveReplyTemplate": settings.leave_reply_template,
        "deniedBlockedTemplate": settings.denied_blocked_template,
        "deniedRequiredTemplate": settings.denied_required_template,
        "deniedAccountAgeTemplate": settings.denied_account_age_template,
        "deniedMemberAgeTemplate": settings.denied_member_age_template,
        "deniedLevelTemplate": settings.denied_level_template,
        "deniedLinkedTemplate": settings.denied_linked_template,
    })
}

/// The settings as the dashboard reads them.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownSettings<'a> {
    pub guild_id: &'a str,
    pub locale: &'static str,
    pub manager_role_ids: &'a [String],
    pub required_role_ids: &'a [String],
    pub blocked_role_ids: &'a [String],
    pub min_account_age_days: i32,
    pub min_member_age_days: i32,
    pub min_level: i32,
    pub block_linked_accounts: bool,
    pub bonus_entries: Vec<ListedExtraChance<'a>>,
    pub clan_bonus_enabled: bool,
    pub clan_bonus_weight: i32,
    pub show_bonus_roles: bool,
    /// Kept out by the staff, one by one. Saving the settings lets nobody back in.
    pub blocked_user_ids: &'a [String],
    pub show_participant_count: bool,
    pub show_participants_button: bool,
    pub default_channel_id: Option<&'a str>,
    #[serde(flatten)]
    pub appearance: Cow<'static, Map<String, Value>>,
}

/// The settings a server has, and the language of its usual texts.
pub(super) struct InForce {
    settings: Option<Model>,
    pub(crate) french: bool,
}

impl InForce {
    pub(crate) fn lang(&self) -> Lang {
        Lang::from(appearance::language(self.french))
    }

    /// Those of a server that never saved any are the usual ones.
    pub(super) fn shown<'a>(&'a self, guild_id: &'a str) -> ShownSettings<'a> {
        let french = self.french;
        let locale = appearance::language(french);
        let Some(settings) = &self.settings else {
            return ShownSettings {
                guild_id,
                locale,
                manager_role_ids: &[],
                required_role_ids: &[],
                blocked_role_ids: &[],
                min_account_age_days: 0,
                min_member_age_days: 0,
                min_level: 0,
                block_linked_accounts: false,
                bonus_entries: Vec::new(),
                clan_bonus_enabled: true,
                clan_bonus_weight: 2,
                show_bonus_roles: true,
                blocked_user_ids: &[],
                show_participant_count: false,
                show_participants_button: false,
                default_channel_id: None,
                appearance: Cow::Borrowed(appearance::usual_appearance(french)),
            };
        };
        let chosen = appearance::usable_appearance(&appearance_of(settings));
        ShownSettings {
            guild_id: &settings.guild_id,
            locale,
            manager_role_ids: settings.manager_role_ids.as_deref().unwrap_or_default(),
            required_role_ids: settings.required_role_ids.as_deref().unwrap_or_default(),
            blocked_role_ids: settings.blocked_role_ids.as_deref().unwrap_or_default(),
            min_account_age_days: settings.min_account_age_days,
            min_member_age_days: settings.min_member_age_days,
            min_level: settings.min_level,
            block_linked_accounts: settings.block_linked_accounts,
            bonus_entries: appearance::extra_chances(&settings.bonus_entries),
            clan_bonus_enabled: settings.clan_bonus_enabled,
            clan_bonus_weight: settings.clan_bonus_weight,
            show_bonus_roles: settings.show_bonus_roles,
            blocked_user_ids: &settings.blocked_user_ids,
            show_participant_count: settings.show_participant_count,
            show_participants_button: settings.show_participants_button,
            default_channel_id: appearance::channel_id(settings.default_channel_id.as_deref()),
            appearance: Cow::Owned(appearance::usual_appearance_with(french, chosen)),
        }
    }
}

/// The settings in force on the server. They are the server's own, even inside
/// a network.
pub(super) async fn in_force(engine: &AEngine, guild_id: &str) -> Result<InForce, DbErr> {
    let (settings, french) = tokio::join!(
        search!(Entity => GuildId eq guild_id.to_string()).first(&engine.db),
        is_french(engine, guild_id)
    );
    Ok(InForce {
        settings: settings?,
        french,
    })
}

/// Without a choice the bot writes in English: the announcements are read by everyone,
/// whatever the language Discord gives one of them.
async fn is_french(engine: &AEngine, guild_id: &str) -> bool {
    server_language::chosen(engine, guild_id).await.as_deref() == Some("fr")
}

/// The language of the announcements, which their buttons answer in.
pub async fn language(engine: &AEngine, guild_id: &str) -> Lang {
    Lang::from(appearance::language(is_french(engine, guild_id).await))
}

#[derive(Serialize)]
pub struct SettingsAnswer<'a> {
    pub config: ShownSettings<'a>,
    pub defaults: &'static Map<String, Value>,
    pub labels: &'static WrittenByBot,
}

/// `GET /giveaways/config`: `{ config, defaults, labels }`. The usual texts
/// come along so that the page can go back to them.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    enter(&engine.db, &member, Doing::Reading).await?;
    let in_force = in_force(&engine, &member.guild_id).await?;

    Ok(Json(SettingsAnswer {
        config: in_force.shown(&member.guild_id),
        defaults: appearance::usual_appearance(in_force.french),
        labels: appearance::written_by_bot(in_force.french),
    })
    .into_response())
}
